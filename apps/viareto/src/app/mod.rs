//! The running application without its windows.
//!
//! [`App`] holds the settings, the open surfaces and the links that wait for
//! an answer. It gets one [`Message`] after the other and answers with
//! [`Effect`]s. It never waits: whatever takes time is a [`Job`] that somebody
//! else does, so the whole behavior can be tested without a window, a browser
//! or a thread.
//!
//! No link is lost on the way: every question ends in an answer or because
//! the user gives its link up. What still waits when the program ends is asked
//! about at the next start.

mod asking;
mod automation;
mod conditions;
mod diagnostics;
mod each;
mod editor;
mod folder;
mod history;
mod launch;
mod log;
mod managed;
mod menu;
mod modes;
mod options;
mod picker;
mod place;
mod registration;
mod rules;
mod script;
mod services;
mod several;
mod shell;
mod shortcuts;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(any(test, paddle))]
mod updates;
mod welcome;
mod went;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use asking::Asked;
use viareto_core::checks::{Finding, Verdict};
use viareto_core::copied;
use viareto_core::event::Event as LinkEvent;
use viareto_core::feature::Platform;
use viareto_core::held;
use viareto_core::history as kept;
use viareto_core::link::Link;
use viareto_core::memory::Memory;
use viareto_core::modes::from_millis;
use viareto_core::ports::{
    AtLogin, Availability, Calendar, DefaultBrowser, NextStep, Place, PortError, Store, Zone,
};
use viareto_core::report::Crash;
use viareto_core::request::{Channel, Confidence, Force, Keys, Source, SourceApp};
use viareto_core::role;
use viareto_core::route::{Lost, Opened, Question};
use viareto_core::rules::file::{self, Import};
use viareto_core::rules::{Rule, move_above, put};
use viareto_core::say;
use viareto_core::settings::{self, Settings, SettingsFile};
use viareto_core::shortcuts::Command;
use viareto_core::target::{AppId, Target};
use viareto_core::text::{self, Language};
use viareto_core::waiting::List;
use viareto_core::went::{Kind, Trace, Went};
use viareto_ui_model::{
    Action, Alert, Button, ButtonRole, Change, Content, Dialog, Event, Extent, Frame, Key,
    Listened, Modifier, Notice, Origin, Picker, Piece, Screen, Selected, Sender, Serial, Shortcut,
    Signal, Surface, Tone,
};

#[cfg(any(test, sells))]
use crate::edition::{Edition, trial};
#[cfg(any(test, sells))]
use crate::shop;
use crate::work::{Arrival, Asker, Job, Outcome, Routed, Seen, Standing};
use each::Each;
use editor::Editor;
use history::History;
use log::Log;
use menu::{Entered, News};
use modes::Moment;
use options::{Desktop, Window};
use registration::Attempt;
use script::{Owner, ScriptEditor};
use shortcuts::Shortcuts;
pub use shortcuts::{KeysWish, Said};

/// Reads a label in the current language when a window needs it.
type Label = fn() -> String;

/// Where feedback goes. The page opens like any other link.
const FEEDBACK_PAGE: &str = "https://github.com/stokaro/viareto/issues/new";
/// The App Store notice has no links to the website checkout. Its address
/// stays the same before and after a purchase.
const PRIVACY_PAGE: &str = if cfg!(all(
    target_os = "macos",
    feature = "mac-app-store",
    not(feature = "paddle")
)) {
    "https://viareto.com/app-store/privacy"
} else {
    "https://viareto.com/privacy"
};
/// Everything that a script gets, with examples.
const SCRIPTS_PAGE: &str = "https://github.com/stokaro/viareto/blob/main/docs/scripts.md";

/// The title of an alert when links are still in the history.
fn not_cleared() -> String {
    say!("history-not-cleared")
}

/// The mode is looked at again at least this often while it changes by itself.
/// A computer that sleeps does not count the time, and the menu says how many
/// minutes are left.
const MOST_WAIT: Duration = Duration::from_secs(60);

/// Older messages go when there are more than this.
const MOST_MESSAGES: usize = 20;

/// Something the application has to react to.
#[derive(Debug)]
pub enum Message {
    /// From the store that sells this edition.
    #[cfg(any(test, sells))]
    Store(shop::News),
    /// An action of Shortcuts wants to send links there. Without a destination
    /// the question is whether everything is unlocked.
    #[cfg(any(test, sells))]
    MayOpen(Option<Target>, std::sync::mpsc::Sender<bool>),
    /// From the updater of the edition that no store updates.
    #[cfg(any(test, paddle))]
    Updater(crate::updates::News),
    /// From the shell, with the keys that were held then.
    Signal(Signal, Availability<Keys>),
    /// From a program that the system started for a click.
    Arrived(Arrival),
    /// Another program of Viareto changed the settings.
    SettingsChanged,
    /// Something happened to links while the log was open.
    Logged(Vec<LinkEvent>),
    /// A job is done.
    Done(Outcome),
    /// The time of [`Effect::Wake`] is over.
    Woke,
    /// The time of [`Effect::Gather`] is over.
    Gathered,
    /// The time of [`Effect::LookLater`] is over.
    Look,
    /// The time of the [`Effect::Tick`] with this number is over.
    Ticked(usize),
    /// A focus session of the system has begun or ended.
    FocusSession(bool),
    /// Another app may be the default browser now.
    RoleChanged,
    /// From a desktop that assigns the keys of the shortcuts.
    Keys(Said),
    /// See [`Signal::WithToken`]. A job gives the token back with its answer.
    WithToken(String, Box<Message>),
}

/// Something the application wants.
#[derive(Debug)]
pub enum Effect {
    Show(Box<Frame>),
    Hide(Surface),
    /// Gets the picker ready for the first question. Nothing is shown.
    Prepare(Box<Picker>),
    Do(Job),
    /// The token for the next effect, which can bring a window to the front.
    Pass(String),
    /// The shell asks the system for the default browser. If it cannot, the
    /// job [`Job::Register`] does.
    Claim,
    /// Gives the links to these browsers. `path` is the one for https, for a
    /// system that the shell has to ask.
    GiveBack {
        path: Option<PathBuf>,
        successors: DefaultBrowser,
    },
    /// See [`viareto_ui_model::Shell::ask_for_notices`].
    AskForNotices,
    Notify(Notice),
    Withdraw(Key),
    /// Sends [`Message::Woke`] after two seconds or so.
    Wake,
    /// Sends [`Message::Gathered`] after [`viareto_core::went::GATHER`].
    Gather,
    /// Sends [`Message::Look`] after 15 seconds or so.
    LookLater,
    /// Sends [`Message::Ticked`] with this number after this time.
    Tick(usize, Duration),
    /// From now on this happens to a link when the user copies it.
    Tidy(settings::Clipboard),
    /// From now on these keys work in every app.
    Listen(Vec<(Key, Shortcut)>),
    /// The same on a desktop that assigns the keys. The answer is a
    /// [`Message::Keys`].
    AskDesktop(KeysWish),
    OpenMenu,
    /// The sizes for the windows, before the first one opens.
    Size(Vec<(Surface, Extent)>),
    /// For a screen reader, see [`viareto_ui_model::Shell::say`].
    Say(Surface, String),
    /// For the log. The user sees it in the menu as well.
    Tell(String),
    /// The answer is a [`Message::Store`].
    #[cfg(any(test, sells))]
    AskStore(shop::Wish),
    /// The answers are [`Message::Updater`].
    #[cfg(any(test, paddle))]
    AskUpdater(crate::updates::Wish),
    Quit,
}

pub struct App<S> {
    file: SettingsFile<S>,
    system_language: &'static Language,
    calendar: Box<dyn Calendar>,
    zone: Box<dyn Zone>,
    platform: Platform,
    /// Whether there is a place for the icon.
    has_tray: bool,
    seen: Seen,
    tray: Option<Screen>,
    asked: Option<Asked>,
    /// Every link that waits for an answer. The picker shows them all, unless
    /// the user has put it away.
    waiting: List,
    /// The window that gives each link a destination of its own. While it is
    /// open there is no picker.
    each: Option<(Each, Screen)>,
    /// What the file with those links has.
    written: asking::Written,
    /// What it should have, after a problem.
    not_written: Option<asking::Written>,
    /// The links from the last time have been asked about.
    has_asked_again: bool,
    /// The shell has seen a picker, or got one with [`Effect::Prepare`].
    has_prepared: bool,
    /// The settings window, while it is open.
    options: Option<(Window, Screen)>,
    /// The window with one rule, while it is open.
    editor: Option<(Editor, Screen)>,
    /// The window with one script, while it is open.
    script: Option<(ScriptEditor, Screen)>,
    /// The window with the opened links, while it is open.
    history: Option<(History, Screen)>,
    /// The log. Nobody records anything while it is closed.
    log: Option<(Log, Screen)>,
    /// The welcome window, while it is open.
    welcome: Option<Screen>,
    /// The welcome window opens as soon as the system has been looked at.
    is_first_start: bool,
    /// Why a change in the welcome window failed.
    welcome_failed: Option<String>,
    attempt: Attempt,
    /// Why Viareto could not become the default browser, for a message in the
    /// menu once it is certain that it is not.
    unclaimed: Option<String>,
    /// The notice about a lost default browser may still be on the screen.
    has_notice: bool,
    /// Why the system does not show notices.
    no_notices: Option<viareto_ui_model::ShellProblem>,
    /// Viareto is giving the links back, so that they go is no loss.
    gives_back: bool,
    /// The user wants Viareto to be the default browser.
    claims: bool,
    /// Why the links may still be here.
    not_given: Option<String>,
    /// [`Message::Woke`] is on its way.
    will_wake: bool,
    memory: Memory,
    /// The user has deleted everything. Nothing is remembered before the next
    /// start, or the file would be back at once.
    forgets: bool,
    /// What [`Effect::Tidy`] said last.
    tidy: settings::Clipboard,
    /// What [`Job::LetPagesAsk`] said last.
    pages_ask: bool,
    shortcuts: Shortcuts,
    messages: Vec<String>,
    /// One of the messages is a problem, so the icon shows even when the
    /// user has hidden it.
    has_problem: bool,
    /// The messages are in front of the user now.
    /// What the user reads in front of everything.
    front: Option<Front>,
    /// Where the last links went.
    trace: Trace,
    /// [`Message::Gathered`] is on its way.
    gathers: bool,
    /// The notices about links that the user may still see.
    told_of: Vec<Kind>,
    /// The number of the last [`Effect::Tick`], and when its time is over.
    tick: (usize, Option<SystemTime>),
    /// A focus session of the system is on.
    in_session: bool,
    /// The looks into the folder with the settings, if there is one.
    looks: folder::Looks,
    /// Jobs without an answer yet.
    jobs: usize,
    leaving: bool,
    effects: Vec<Effect>,
}

impl<S: Store> App<S> {
    pub fn new(
        store: S,
        calendar: Box<dyn Calendar>,
        zone: Box<dyn Zone>,
        platform: Platform,
    ) -> App<S> {
        let (file, problem) = SettingsFile::open(store);
        let system_language = text::language();
        if let Some(language) = file.settings().language.as_deref().and_then(text::named) {
            text::speak(language);
        }
        let memory = Memory::read(file.store());
        let waiting = List::read(file.store());
        let mut app = App {
            file,
            system_language,
            calendar,
            zone,
            platform,
            seen: Seen::default(),
            tray: None,
            asked: None,
            written: asking::Written::of(&waiting),
            not_written: None,
            waiting,
            has_asked_again: false,
            each: None,
            has_prepared: false,
            options: None,
            editor: None,
            script: None,
            history: None,
            log: None,
            welcome: None,
            has_tray: true,
            is_first_start: false,
            welcome_failed: None,
            attempt: Attempt::None,
            unclaimed: None,
            has_notice: false,
            no_notices: None,
            gives_back: false,
            claims: false,
            not_given: None,
            will_wake: false,
            memory,
            forgets: false,
            tidy: settings::Clipboard::default(),
            pages_ask: false,
            shortcuts: Shortcuts::default(),
            messages: Vec::new(),
            has_problem: false,
            front: None,
            trace: Trace::default(),
            gathers: false,
            told_of: Vec::new(),
            tick: (0, None),
            in_session: false,
            looks: folder::Looks::default(),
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

    fn moment(&self) -> Moment<'_> {
        Moment {
            at: self.calendar.now(),
            calendar: &*self.calendar,
            zone: &*self.zone,
        }
    }

    /// The desktop assigns the keys that work in every app, and no program can
    /// take them. To be called before the first message.
    pub fn leave_keys_to_desktop(&mut self) {
        self.shortcuts.leave_to_desktop();
    }

    /// This edition is sold in a store. To be called before the first message.
    #[cfg(any(test, sells))]
    pub fn sell(&mut self) {
        self.seen.edition = Edition::SOLD;
        #[cfg(all(paddle, not(test)))]
        {
            self.seen.shop.checkout = Some(env!("VIARETO_CHECKOUT_URL"));
        }
    }

    #[cfg(any(test, sells))]
    fn set_edition(&mut self, next: Edition) {
        let old = self.seen.edition;
        if old != next {
            self.seen.edition = next;
            if old.limited() != next.limited() {
                self.choices_changed();
                self.draw_tray();
                self.draw_windows();
            } else {
                self.draw_options();
            }
        }
    }

    #[cfg(any(test, sells))]
    fn store_says(&mut self, news: shop::News) {
        let now = self.calendar.now();
        let mut next = self.seen.edition;
        if let shop::News::Access { owns, trial } = news {
            next = next.purchased(owns);
            if let Some(start) = trial {
                next = next.step(trial::Event::Verified(start), now);
            }
        }
        let next = next.step(trial::Event::Check, now);
        self.seen.shop.hear(&news);
        if self.seen.edition == next {
            self.draw_options();
            return;
        }
        // What the user was told about a request is over: it was approved, or
        // done on another computer.
        self.seen.shop.last = None;
        self.set_edition(next);
        // After a refund there is an offer again, and it needs a price.
        if self.options.is_some() {
            self.ask_store(shop::Wish::Price);
        }
    }

    /// Only the settings call this, never a click.
    #[cfg(any(test, sells))]
    fn ask_store(&mut self, wish: shop::Wish) {
        if !matches!(self.seen.edition, Edition::Store { free: true, .. }) {
            return;
        }
        // A delayed press must not restart an active or expired trial.
        if wish == shop::Wish::Trial && self.seen.edition.trial() != trial::Trial::Unused {
            return;
        }
        #[cfg(any(test, paddle))]
        if let Some(page) = self.seen.shop.checkout {
            // The website shows the current price. Never contact it for a
            // settings refresh, or interpret opening checkout as a purchase.
            if wish == shop::Wish::Buy && self.seen.shop.waits.is_none() {
                self.open_page(page);
            }
            if !matches!(wish, shop::Wish::Trial | shop::Wish::Restore) {
                return;
            }
        }
        if self.seen.shop.ask(wish) {
            self.effects.push(Effect::AskStore(wish));
        }
    }

    /// Takes one message and returns what has to happen, in this order.
    pub fn handle(&mut self, message: Message) -> Vec<Effect> {
        // A scheduled wake can arrive late, for example after sleep.
        // Expire the trial before accepting a link or an old choice. A store
        // reply checks the clock as part of the same transition. Briefly
        // entering free mode before a purchase would erase pending choices.
        #[cfg(any(test, sells))]
        if !matches!(
            message,
            Message::Store(_) | Message::WithToken(..) | Message::Signal(Signal::WithToken(..), _)
        ) {
            self.set_edition(
                self.seen
                    .edition
                    .step(trial::Event::Check, self.calendar.now()),
            );
        }
        match message {
            Message::WithToken(token, message) => {
                return with_token(&token, self.handle(*message));
            }
            Message::Signal(Signal::WithToken(token, signal), keys) => {
                return with_token(&token, self.handle(Message::Signal(*signal, keys)));
            }
            Message::Signal(signal, keys) => self.signal(signal, keys),
            #[cfg(any(test, sells))]
            Message::Store(news) => self.store_says(news),
            #[cfg(any(test, sells))]
            Message::MayOpen(target, answer) => {
                let allowed = !self.seen.edition.limited()
                    || target
                        .is_some_and(|target| self.seen.choices(self.settings()).allows(&target));
                // The action has waited long enough when nobody listens.
                let _ = answer.send(allowed);
            }
            #[cfg(any(test, paddle))]
            Message::Updater(news) => self.updater_says(news),
            Message::Arrived(arrival) => self.route(arrival),
            Message::SettingsChanged => self.refresh(),
            Message::Logged(events) => self.logged(events),
            // Nobody counts these, see [`folder`].
            Message::Done(Outcome::Exchanged(result)) => self.exchanged(result),
            Message::Look => self.time_to_look(),
            Message::Done(outcome) => {
                self.jobs = self.jobs.saturating_sub(1);
                self.done(outcome);
            }
            Message::Keys(said) => self.keys_said(said),
            Message::Woke => {
                self.will_wake = false;
                if !self.leaving && self.watches() {
                    self.start(Job::LookAtDefault);
                }
            }
            Message::Gathered => self.gathered(),
            Message::Ticked(number) => {
                if self.tick.0 == number {
                    self.tick.1 = None;
                    self.draw_tray();
                    self.draw_windows();
                }
            }
            Message::FocusSession(is_on) => self.focus_session(is_on),
            Message::RoleChanged if self.leaving => {}
            Message::RoleChanged => self.start(Job::LookAtDefault),
        }
        // A write from the menu, a picker or another window can read a
        // new language before the file notification reaches us.
        if self.apply_language() {
            self.draw_tray();
            self.draw_options();
            self.draw_history();
        }
        if self.settings().clipboard != self.tidy {
            self.tidy = self.settings().clipboard.clone();
            self.effects.push(Effect::Tidy(self.tidy.clone()));
        }
        // A browser that comes later gets its file at the next start.
        if self.settings().links.extension != self.pages_ask {
            self.pages_ask = self.settings().links.extension;
            self.start(Job::LetPagesAsk(self.pages_ask));
        }
        if let Some(wanted) = self.shortcuts.tell(self.file.settings()) {
            self.effects.push(Effect::Listen(wanted));
        }
        self.keep_waiting();
        self.keep_time();
        self.keep_in_step();
        if !self.settings().picker.last_choice {
            self.forget_choices();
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
                self.effects.push(Effect::Size(self.sizes()));
                self.draw_tray();
                self.look();
                self.look_for_keys();
                self.look_into_folder();
                self.look_for_crash();
            }
            Signal::Arrived(arrived) => {
                let source = source(arrived.sender);
                let channel = match arrived.origin {
                    Origin::Click => Channel::Click,
                    Origin::Handoff => Channel::Handoff,
                    Origin::Airdrop => Channel::Airdrop,
                };
                let (rules, files): (Vec<PathBuf>, Vec<PathBuf>) = arrived
                    .files
                    .into_iter()
                    .partition(|path| file::has_name(path));
                self.open_rules(rules);
                let files = files.iter().map(|file| file.to_string_lossy().into_owned());
                let texts: Vec<String> = arrived.links.into_iter().chain(files).collect();
                if !texts.is_empty() {
                    self.route(Arrival {
                        texts,
                        channel,
                        keys,
                        source,
                        force: Force::default(),
                        clicked: arrived.clicked,
                        held: None,
                    });
                }
            }
            Signal::Selected(selected) => self.open_selected(selected, keys),
            Signal::Opening(_) => {
                self.refresh();
                self.draw_tray();
                self.look();
                self.read_history();
                self.draw_windows();
            }
            // Somebody who starts a program that has no window wants to see
            // one. At the first start it comes by itself.
            Signal::Reopened if self.is_first_start => {}
            Signal::Reopened if self.welcome.is_some() => self.open_welcome(),
            // There is no menu that could bring them back.
            Signal::Reopened if !self.has_tray && self.reminds() => {
                self.show_waiting();
            }
            // A Mac URL handler can be reopened while the picker is up.
            // Keep the question alone. The Settings command is explicit.
            Signal::Reopened if self.platform == Platform::Macos && self.asked.is_some() => {}
            Signal::Reopened => self.open_options(),
            Signal::Used(event) => self.used(&event, keys),
            // The ports of the system have it already.
            Signal::CameForward(_) => {}
            Signal::Ending => self.leave(),
            Signal::Claimed(result) if self.gives_back => {
                self.not_given = result.err().map(shell::explain);
                self.gave_back();
            }
            Signal::Claimed(Ok(())) => {
                self.attempt = Attempt::None;
                self.start(Job::LookAtDefault);
                self.examine();
            }
            Signal::Claimed(Err(problem)) => self.not_claimed(shell::explain(problem)),
            Signal::Shortcut { key, closed_menu } => self.shortcut_pressed(&key, closed_menu),
            Signal::Listening(listened) => self.listening(&listened),
            Signal::HasTray(has_tray) => {
                self.has_tray = has_tray;
                self.draw_options();
                self.draw_welcome();
            }
            Signal::Sized(surface, extent) => {
                let size = (extent.width, extent.height);
                self.remember(|memory| {
                    memory.windows.insert(surface.name().to_owned(), size);
                });
            }
            Signal::Noticed { notice, button } => self.noticed(&notice, button.as_ref()),
            Signal::Notices(result) => {
                self.no_notices = result.err();
                self.draw_options();
            }
            Signal::Failed(problem) => self.tell(shell::explain(problem)),
            // `handle` has taken it apart.
            Signal::WithToken(_, signal) => self.signal(*signal, keys),
        }
    }

    fn done(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Seen(mut seen) => {
                // A fresh explanation may already have arrived while this
                // older inventory was still looking for browsers.
                if seen.access.needs_translation()
                    && self.seen.access.language == text::language().tag
                {
                    seen.access = self.seen.access.clone();
                }
                let standing = seen.standing.clone();
                // A browser inventory has no say over store access.
                seen.edition = self.seen.edition;
                #[cfg(any(test, sells))]
                {
                    seen.shop = self.seen.shop.clone();
                }
                #[cfg(any(test, paddle))]
                {
                    seen.updates = self.seen.updates.clone();
                }
                self.seen = *seen;
                self.refresh_access();
                self.stands(standing);
                if std::mem::take(&mut self.is_first_start) {
                    self.welcome();
                }
                self.prepare_picker();
                self.ask_again();
            }
            Outcome::NotAllowed { title, why } => {
                if let Some((window, _)) = &mut self.options {
                    window.fail_with(title, why);
                }
                self.draw_options();
            }
            Outcome::Access(access) => {
                if access.language == text::language().tag && self.seen.access.needs_translation() {
                    self.seen.access = access;
                    self.draw_tray();
                    self.draw_windows();
                }
            }
            Outcome::Default(standing) => self.stands(standing),
            Outcome::Registered(result) => self.registered(result),
            Outcome::GaveBack(result) => {
                if let Err(problem) = result {
                    self.tell_not_given(problem);
                }
                self.gave_back();
            }
            Outcome::Routed(routed) => self.routed(routed),
            Outcome::AtLogin(result) => self.login_changed(result),
            Outcome::Named { result, by } => {
                match by {
                    Asker::Editor | Asker::Sources => {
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
            Outcome::Automations(list) => {
                if let Some((editor, _)) = &mut self.editor {
                    editor.listed(list);
                }
                self.draw_editor();
            }
            Outcome::Tried(ran) => {
                if let Some((script, _)) = &mut self.script {
                    script.ran(ran);
                }
                self.draw_script();
            }
            Outcome::RulesRead(result) => self.rules_read(result),
            Outcome::Examined { findings, number } => self.examined(number, findings),
            Outcome::Tested(finding) => self.tested(finding),
            Outcome::Reported(text) => {
                if let Some((window, _)) = &mut self.options {
                    window.show_report(text);
                }
                self.draw_options();
            }
            Outcome::RulesWritten(Ok(())) => {}
            Outcome::Exchanged(result) => self.exchanged(result),
            Outcome::FolderSeen { folder, found } => self.folder_seen(folder, found),
            Outcome::FolderUsed(result) => self.folder_used(result),
            Outcome::RulesWritten(Err(problem)) => {
                self.rules_failed(say!("rules-not-exported"), problem);
            }
            Outcome::Done(Ok(())) => self.draw_tray(),
            Outcome::Done(Err(problem)) => self.tell(problem),
        }
    }

    /// Tells once that Viareto has made a mistake the last time.
    fn look_for_crash(&mut self) {
        let store = self.file.store();
        let Some(mut crash) = Crash::read(store).filter(|crash| !crash.told) else {
            return;
        };
        crash.told = true;
        // Otherwise the message comes again, which is better than never.
        let _ = crash.write(store);
        self.tell(say!("crash-told"));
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
        let settings = self.settings();
        let own = settings.primary.iter().chain([&settings.alternative]);
        let of_modes = settings.modes.iter();
        let own = own.chain(of_modes.flat_map(|mode| mode.primary.iter().chain(&mode.alternative)));
        let own = own.chain(settings.for_now.iter().map(|for_now| &for_now.target));
        let own = own.chain(settings.lent());
        apps.extend(own.flat_map(rules::apps_of).cloned());
        if let Some((window, _)) = &self.options {
            apps.extend(window.apps());
        }
        if let Some((editor, _)) = &self.editor {
            apps.extend(editor.apps());
        }
        if let Some((history, _)) = &self.history {
            apps.extend(history.apps());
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

    /// A check begun before the change of language may finish after it.
    fn refresh_access(&mut self) {
        if !self.leaving && self.seen.access.needs_translation() {
            self.start(Job::ReadAccess);
        }
    }

    /// Follow the last successful write. An imported file may name a
    /// language that this version does not have.
    fn apply_language(&mut self) -> bool {
        let chosen = self.settings().language.as_deref().and_then(text::named);
        let language = chosen.unwrap_or(self.system_language);
        if language.tag == text::language().tag {
            return false;
        }
        text::speak(language);
        self.refresh_access();
        self.examine();
        self.draw_log();
        self.draw_script();
        self.draw_editor();
        self.draw_welcome();
        self.draw_picker();
        self.draw_each();
        true
    }

    /// Reads the settings again if another program or the user changed the
    /// file, and shows what is different.
    fn refresh(&mut self) {
        let (changed, problem) = self.file.refresh();
        self.apply_language();
        if let Some(problem) = problem {
            self.tell(problem);
        }
        if changed {
            self.draw_tray();
            self.draw_windows();
            self.look_for_apps();
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        self.change_now(|settings, _, _| change(settings));
    }

    /// Changes something that depends on the mode in force.
    fn change_now(&mut self, change: impl FnOnce(&mut Settings, SystemTime, &dyn Zone)) {
        let (at, zone) = (self.calendar.now(), &*self.zone);
        if let Err(error) = self.file.update(|settings| change(settings, at, zone)) {
            self.tell(say!("settings-not-saved", error = error.to_string()));
        }
        self.draw_tray();
        self.draw_windows();
    }

    // The modes.

    /// Asks to be woken while the mode or the primary browser changes by
    /// itself.
    fn keep_time(&mut self) {
        let now = self.calendar.now();
        let next = self.settings().next_change(now, &*self.zone);
        #[cfg(any(test, sells))]
        let next = next
            .into_iter()
            .chain(self.seen.edition.trial().deadline())
            .min();
        let Some(next) = next.filter(|_| !self.leaving) else {
            return;
        };
        let wait = next.duration_since(now).unwrap_or_default().min(MOST_WAIT);
        let (number, due) = self.tick;
        if due.is_none_or(|due| due > now + wait) {
            self.tick = (number + 1, Some(now + wait));
            self.effects.push(Effect::Tick(number + 1, wait));
        }
    }

    fn mode_used(&mut self, wish: modes::Wish) {
        let minutes = |minutes: u64| Duration::from_secs(minutes * 60);
        self.change_now(|settings, at, zone| match wish {
            modes::Wish::Switch(id) => settings.switch_mode(&id, at, zone),
            modes::Wish::Follow => settings.follow_schedule(),
            modes::Wish::Lend(target, time) => settings.lend(target, at + minutes(time)),
            modes::Wish::Extend(time) => {
                if let Some(for_now) = settings.for_now(at).cloned() {
                    let until = from_millis(for_now.until) + minutes(time);
                    settings.lend(for_now.target, until);
                }
            }
            modes::Wish::End => settings.for_now = None,
        });
    }

    /// The user looks at another app, so a notice says which mode it is now.
    fn next_mode(&mut self) {
        self.refresh();
        if self.settings().modes.is_empty() {
            return;
        }
        let now = self.moment().in_force(self.settings()).mode.id;
        let next = self.settings().mode_after(&now).to_owned();
        self.mode_used(modes::Wish::Switch(next));
        let notice = modes::notice(self.settings(), &self.seen, self.moment());
        self.effects.push(Effect::Notify(notice));
    }

    fn focus_session(&mut self, is_on: bool) {
        self.refresh();
        self.in_session = is_on;
        let settings = self.settings();
        let Some(mode) = settings.session_mode().map(str::to_owned) else {
            return;
        };
        if is_on {
            self.change(|settings| settings.begin_focus(None, Some(mode)));
        } else if settings
            .focus
            .as_ref()
            .and_then(|focus| focus.mode.as_ref())
            == Some(&mode)
        {
            self.change(Settings::end_focus);
        }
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
            &self.waiting,
            &self.trace,
            News {
                messages: self.messages.len(),
                has_problem: self.has_problem,
                reminds: self.reminds(),
                is_lost: self.settings().default_browser.warn && self.memory.roles.are_lost(),
            },
            self.moment(),
            self.platform,
        ));
        let dialog = self.front.as_ref().map(|front| {
            Dialog::Alert(match front {
                Front::Messages => Alert {
                    title: say!("messages-title"),
                    text: self.messages.join("\n\n"),
                    tone: Tone::Info,
                    buttons: vec![Button::new(menu::CLOSE, say!("ok")).role(ButtonRole::Default)],
                },
                Front::Links(links) => went::alert(links, self.settings(), self.platform),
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

    /// Shows what is in a file with rules. One preview is open at a time.
    fn open_rules(&mut self, files: Vec<PathBuf>) {
        if let Some(file) = files.into_iter().next() {
            self.open_options();
            if self.seen.edition.limited() {
                self.inform(say!("store-rules-help"));
                return;
            }
            let files = vec![file.into()];
            self.start(Job::ReadRules { files, tool: None });
        }
    }

    fn route(&mut self, mut arrival: Arrival) {
        // Windows and Linux pass a file the way of a link.
        let rules: Vec<PathBuf> = arrival
            .texts
            .extract_if(.., |text| file::path_of(text).is_some())
            .filter_map(|text| file::path_of(&text))
            .collect();
        if !rules.is_empty() {
            self.open_rules(rules);
            if arrival.texts.is_empty() {
                return;
            }
        }
        self.refresh();
        // The extension can still ask after the option is off.
        if let Some(held) = arrival.held.take_if(|_| !self.settings().links.extension) {
            let link = arrival
                .texts
                .first()
                .and_then(|text| Link::parse(text).ok());
            return held.say(link.map_or(held::Verdict::Leave, held::Verdict::Stay));
        }
        self.route_with(arrival, self.settings().clone());
    }

    fn route_with(&mut self, arrival: Arrival, settings: Settings) {
        self.start(Job::Route {
            edition: self.seen.edition,
            arrival,
            settings: Box::new(settings),
            logged: self.log.is_some(),
        });
    }

    fn routed(&mut self, routed: Routed) {
        if self.seen.browsers.is_empty() {
            self.seen.browsers = routed.browsers;
        }
        self.keep(&routed.opened);
        for message in routed.messages {
            self.tell(message);
        }
        self.trace(routed.opened, routed.closed, routed.lost);
        self.draw_tray();
        if let Some(question) = routed.question {
            self.ask(question, routed.clicked);
        }
    }

    // What the user does.

    fn used(&mut self, event: &Event, keys: Availability<Keys>) {
        let screen = match event.surface {
            Surface::TrayMenu => self.tray.as_ref(),
            Surface::Picker => self.asked.as_ref().map(|asked| &asked.screen),
            Surface::Waiting => self.each.as_ref().map(|(_, screen)| screen),
            Surface::Settings => self.options.as_ref().map(|(_, screen)| screen),
            Surface::Welcome => self.welcome.as_ref(),
            Surface::RuleEditor => self.editor.as_ref().map(|(_, screen)| screen),
            Surface::ScriptEditor => self.script.as_ref().map(|(_, screen)| screen),
            Surface::History => self.history.as_ref().map(|(_, screen)| screen),
            Surface::Log => self.log.as_ref().map(|(_, screen)| screen),
        };
        // A late click on something that has changed does nothing.
        if screen.is_none_or(|screen| screen.check(event).is_err()) {
            return;
        }
        match (event.surface, &event.action) {
            (Surface::TrayMenu, Action::Dismissed) => self.close_front(),
            (Surface::TrayMenu, Action::Used(key, Change::Pressed(held))) => {
                self.menu_used(key, held, keys);
            }
            (Surface::Picker, Action::Dismissed) => self.cancel_picker(),
            (Surface::Picker, Action::FocusLost) => self.defer_picker(),
            (Surface::Picker, Action::Used(key, Change::Pressed(held))) => {
                self.picker_used(key, held, event.serial);
            }
            (Surface::Picker, Action::Used(key, Change::Switched(on))) => {
                self.check_in_picker(key, *on);
            }
            (Surface::Picker, Action::Used(key, Change::Typed(text))) => match key.as_str() {
                picker::FILTER => self.find_choice(text),
                picker::LINK => self.edit_link(Some(text.clone())),
                _ => {}
            },
            (Surface::Waiting, Action::Dismissed) => self.close_each(),
            (Surface::Waiting, Action::Used(key, change)) => self.each_used(key, change),
            (Surface::Settings, Action::Dismissed) => self.close_options(),
            (Surface::Settings, Action::Used(key, change)) => self.options_used(key, change),
            (Surface::Welcome, Action::Dismissed) => self.close_welcome(),
            (Surface::Welcome, Action::Used(key, change)) => self.welcome_used(key, change),
            (Surface::RuleEditor, Action::Dismissed) => self.dismiss_editor(),
            (Surface::RuleEditor, Action::Used(key, change)) => self.editor_used(key, change),
            (Surface::ScriptEditor, Action::Dismissed) => self.dismiss_script(),
            (Surface::ScriptEditor, Action::Used(key, change)) => self.script_used(key, change),
            (Surface::History, Action::Dismissed) => self.dismiss_history(),
            (Surface::History, Action::Used(key, change)) => self.history_used(key, change),
            (Surface::Log, Action::Dismissed) => self.close_log(),
            (Surface::Log, Action::Used(key, change)) => self.log_used(key, change),
            _ => {}
        }
    }

    fn open_copied(&mut self, keys: Availability<Keys>) {
        self.refresh();
        let settings = Box::new(self.settings().clone());
        let logged = self.log.is_some();
        self.start(Job::OpenCopied {
            edition: self.seen.edition,
            settings,
            keys,
            logged,
        });
    }

    fn open_selected(&mut self, selected: Selected, keys: Availability<Keys>) {
        let mut texts: Vec<String> = Vec::new();
        for piece in &selected.pieces {
            let links = match piece {
                Piece::Text(text) => copied::links_in(text),
                Piece::Link(link) => copied::link_in(link).into_iter().collect(),
            };
            for link in links.iter().map(ToString::to_string) {
                if !texts.contains(&link) {
                    texts.push(link);
                }
            }
        }
        if texts.is_empty() {
            return self.tell(say!("service-no-link"));
        }
        self.route(Arrival {
            texts,
            channel: Channel::Services,
            keys,
            source: source(selected.sender),
            force: Force {
                prompt: selected.ask,
                ..Force::default()
            },
            clicked: true,
            held: None,
        });
    }

    fn shortcut_pressed(&mut self, key: &Key, closed_menu: bool) {
        // The keys of the shortcut itself are held now, and they say nothing
        // about the link.
        match shortcuts::command(key) {
            // The same keys close the menu.
            Some(Command::OpenMenu) if closed_menu => {}
            Some(Command::OpenMenu) => self.effects.push(Effect::OpenMenu),
            Some(Command::OpenCopied) => self.open_copied(Availability::Available(Keys::NONE)),
            Some(Command::OpenCopiedAlternative) => {
                let key = self.settings().held_key(self.platform);
                self.open_copied(Availability::Available(Keys::NONE.with(key)));
            }
            Some(Command::NextMode) => self.next_mode(),
            None => {}
        }
    }

    /// The system says which shortcuts work.
    fn listening(&mut self, listened: &[Listened]) {
        let heard = self.shortcuts.heard(listened, self.platform);
        for problem in heard.problems {
            self.tell(problem);
        }
        if let Some((command, shortcut)) = heard.accepted {
            if command == Command::NextMode {
                self.effects.push(Effect::AskForNotices);
            }
            self.change(|settings| settings.shortcuts.set(command, Some(shortcut)));
        } else {
            self.draw_options();
        }
    }

    /// Asks whether the desktop can assign keys, if nobody else can.
    fn look_for_keys(&mut self) {
        let wish = self.shortcuts.look();
        self.effects.extend(wish.map(Effect::AskDesktop));
    }

    fn keys_said(&mut self, said: Said) {
        match &said {
            Said::Assigned(Ok(keys)) => {
                let was_answered = keys.is_some();
                let with_modes = was_answered && self.shortcuts.asked_for_modes();
                self.remember(|memory| {
                    memory.answered_for_keys = was_answered;
                    memory.answered_for_modes = with_modes;
                });
            }
            // With the window open, the page says it.
            Said::Assigned(Err(why)) if self.options.is_none() => {
                self.tell(say!("shortcuts-broken", why = why));
            }
            _ => {}
        }
        let memory = &self.memory;
        let (was_answered, with_modes) = (memory.answered_for_keys, memory.answered_for_modes);
        let wish = self.shortcuts.said(said, was_answered, with_modes);
        self.effects.extend(wish.map(Effect::AskDesktop));
        self.draw_options();
    }

    fn close_front(&mut self) {
        match self.front.take() {
            Some(Front::Messages) => {
                self.messages.clear();
                self.has_problem = false;
            }
            Some(Front::Links(_)) => {}
            None => return,
        }
        self.draw_tray();
    }

    fn menu_used(&mut self, key: &Key, held: &[Modifier], keys: Availability<Keys>) {
        if self.recent_used(key) {
            return;
        }
        match key.as_str() {
            registration::BECOME_DEFAULT => self.claim(),
            menu::MESSAGES => {
                self.front = Some(Front::Messages);
                self.draw_tray();
            }
            menu::CLOSE => self.close_front(),
            menu::WAITING => self.show_waiting(),
            menu::OPEN_COPIED => self.open_copied(keys),
            menu::HISTORY => self.open_history(),
            menu::LOG => self.open_log(),
            menu::SETTINGS => self.open_options(),
            menu::FEEDBACK => self.open_page(FEEDBACK_PAGE),
            #[cfg(any(test, paddle))]
            updates::UPDATES => self.ask_updater(crate::updates::Wish::Check),
            menu::QUIT => self.leave(),
            went::ELSEWHERE | went::ORIGIN => self.alert_used(key),
            _ => match menu::entered(key, self.file.settings(), &self.seen) {
                Some(Entered::Start(place)) => self.start_browser(place),
                Some(Entered::Place(place)) if held.contains(&Modifier::Alt) => {
                    self.start_browser(place);
                }
                Some(Entered::Place(place)) => {
                    self.change_now(|settings, at, zone| {
                        settings.choose_primary(place.target(), at, zone);
                    });
                }
                Some(Entered::Ask) => {
                    self.change_now(|settings, at, zone| {
                        settings.choose_primary(Target::Prompt, at, zone);
                    });
                }
                Some(Entered::Mode(wish)) => self.mode_used(wish),
                None => {}
            },
        }
    }

    /// Opens a page of Viareto like any other link.
    fn open_page(&mut self, page: &str) {
        self.route(own_arrival(page));
    }

    // The settings window.

    /// Opens the window with this page.
    fn open_page_of_options(&mut self, page: &str) {
        self.remember(|memory| memory.settings_page = Some(page.to_owned()));
        if let Some((window, _)) = &mut self.options
            && matches!(window.turn_to(page), options::Wish::Examine)
        {
            self.examine();
        }
        self.open_options();
    }

    /// Opens the window, or brings the open one to the front.
    fn open_options(&mut self) {
        if self.leaving {
            return;
        }
        self.refresh();
        self.look();
        self.look_for_keys();
        #[cfg(any(test, sells))]
        self.ask_store(shop::Wish::Price);
        if self.options.is_none() {
            let window = Window::new(self.memory.settings_page.as_deref());
            let (content, _) = window.describe(
                self.file.settings(),
                &self.seen,
                &self.attempt,
                &self.shortcuts,
                Desktop {
                    platform: self.platform,
                    has_tray: self.has_tray,
                    no_notices: self.no_notices.clone().map(shell::explain).as_deref(),
                    folder: self.file.folder(),
                },
                self.moment(),
            );
            self.options = Screen::new(Surface::Settings, content).map(|screen| (window, screen));
        } else {
            self.draw_options();
        }
        self.show_options_again();
        self.watch();
        self.examine();
    }

    /// Examines everything that a link needs, while the page with the results
    /// is open.
    fn examine(&mut self) {
        if self.leaving {
            return;
        }
        if let Some((window, _)) = &mut self.options
            && window.page() == diagnostics::DIAGNOSTICS
        {
            let number = window.diagnostics.begin();
            let settings = Box::new(self.file.settings().clone());
            self.start(Job::Examine { settings, number });
        }
    }

    fn examined(&mut self, number: usize, findings: Vec<Finding>) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        let words = window.diagnostics.examined(number, findings);
        self.draw_options();
        self.effects
            .extend(words.map(|words| Effect::Say(Surface::Settings, words)));
    }

    fn tested(&mut self, finding: Finding) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        let is_lost = finding.verdict == Verdict::Failed;
        let words = window.diagnostics.tested(finding);
        self.draw_options();
        self.effects.push(Effect::Say(Surface::Settings, words));
        if is_lost {
            // The checks above can be from before the fault.
            self.examine();
        }
    }

    /// Draws the window if something in it has changed. Returns whether it
    /// had.
    fn draw_options(&mut self) -> bool {
        let renamed = self.file.take_renamed();
        let Some((window, screen)) = &mut self.options else {
            return false;
        };
        window.follow(&renamed);
        if self.seen.edition.limited() {
            window.suspend_rules();
        }
        let (content, dialog) = window.describe(
            self.file.settings(),
            &self.seen,
            &self.attempt,
            &self.shortcuts,
            Desktop {
                platform: self.platform,
                has_tray: self.has_tray,
                no_notices: self.no_notices.clone().map(shell::explain).as_deref(),
                folder: self.file.folder(),
            },
            Moment {
                at: self.calendar.now(),
                calendar: &*self.calendar,
                zone: &*self.zone,
            },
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
            self.shortcuts.forget();
            self.effects.push(Effect::Hide(Surface::Settings));
        }
    }

    fn options_used(&mut self, key: &Key, change: &Change) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        if let Some(command) = shortcuts::command(key) {
            self.shortcuts.touched(command);
        }
        match window.used(key, change, self.file.settings(), &self.seen) {
            options::Wish::Nothing => {}
            #[cfg(any(test, sells))]
            options::Wish::Store(wish) => {
                self.ask_store(wish);
                self.draw_options();
            }
            #[cfg(any(test, paddle))]
            options::Wish::Updater(wish) => self.ask_updater(wish),
            options::Wish::Record(command, keys) => self.shortcuts.try_out(
                command,
                keys,
                &self.file.settings().shortcuts,
                self.platform,
            ),
            options::Wish::Change(edit) => {
                let edit = with_session(self.in_session, edit);
                if let Err(error) = self.file.update(edit) {
                    window.fail(error.to_string());
                } else if options::wants_notices(key, change) {
                    self.effects.push(Effect::AskForNotices);
                } else if key.as_str() == options::KEEP_HISTORY
                    && *change == Change::Switched(false)
                {
                    let count = kept::read(self.file.store()).map_or(0, |links| links.len());
                    if count > 0 {
                        window.ask_about_history(count);
                    }
                }
            }
            options::Wish::ClearHistory => {
                if let Err(error) = kept::clear(self.file.store()) {
                    window.fail_with(not_cleared(), error.to_string());
                }
                self.forget_choices();
            }
            options::Wish::DeleteAll => match self.file.reset() {
                Ok(_) => {
                    self.memory = Memory::default();
                    self.forgets = true;
                }
                Err(error) => window.fail(error.to_string()),
            },
            options::Wish::BecomeDefault => self.claim(),
            options::Wish::AskToGiveBack => {
                let names = role::names(&self.successors(), &self.seen.browsers);
                if let Some((window, _)) = &mut self.options {
                    window.ask_to_give_back(names);
                }
            }
            options::Wish::GiveBack => self.give_back(),
            options::Wish::ChooseKeys => {
                let with_modes = !self.settings().modes.is_empty();
                let wish = self.shortcuts.choose(with_modes);
                self.effects.extend(wish.map(Effect::AskDesktop));
            }
            options::Wish::Examine => {
                self.refresh();
                self.examine();
            }
            options::Wish::SendTestLink => {
                let settings = Box::new(self.settings().clone());
                self.start(Job::SendTestLink(settings));
            }
            options::Wish::StartAtLogin(on) => self.start_at_login(on),
            options::Wish::Feedback => self.open_page(FEEDBACK_PAGE),
            options::Wish::Privacy => self.open_page(PRIVACY_PAGE),
            options::Wish::Report => {
                let settings = Box::new(self.settings().clone());
                self.start(Job::Report(settings));
            }
            options::Wish::AskForTitles => self.start(Job::AskForTitles),
            options::Wish::UseMenus => {
                let apps = self.apps();
                self.start(Job::UseMenus { apps });
            }
            options::Wish::AllowFolder { wanted, chosen } => {
                let apps = self.apps();
                self.start(Job::AllowFolder {
                    wanted,
                    chosen,
                    apps,
                });
            }
            options::Wish::AddScript(chosen) => {
                let apps = self.apps();
                self.start(Job::AddScript { chosen, apps });
            }
            options::Wish::Mode(wish) => self.mode_used(wish),
            options::Wish::Welcome => self.open_welcome(),
            options::Wish::EditRule(id) => self.open_editor(id.as_deref()),
            options::Wish::EditScript => self.open_script(Owner::EveryLink),
            options::Wish::NameApp(path) => self.start(Job::NameApp {
                path,
                by: Asker::Settings,
            }),
            options::Wish::ReadRules { files, tool } => {
                self.start(Job::ReadRules { files, tool });
            }
            options::Wish::Job(job) => self.start(job),
            options::Wish::LeaveFolder => self.leave_folder(),
            options::Wish::WriteRules(path) => {
                let (rules, modes) = (self.file.own().rules.clone(), self.settings().modes.clone());
                self.start(Job::WriteRules { path, rules, modes });
            }
        }
        self.apply_language();
        self.remember_page();
        if self.seen.edition.limited() && !self.waiting.is_empty() {
            self.choices_changed();
        }
        self.look_for_apps();
        self.draw_tray();
        self.read_history();
        self.draw_history();
        let is_drawn = self.draw_options();
        if let Change::Moved { item, .. } = change
            && is_drawn
        {
            self.say_place(key, item);
        }
        // The control has changed on the screen already. When the setting has
        // not, the window has to go back to it. A text field is different: it
        // keeps what the user types.
        if changes_itself(change) && !is_drawn {
            self.show_options_again();
        }
    }

    /// Tells the new place of an item that the user has moved. Its line keeps
    /// the keyboard, so a screen reader has nothing to say on its own.
    fn say_place(&mut self, list: &Key, item: &Key) {
        let Some((_, screen)) = &self.options else {
            return;
        };
        let Content::Form(form) = &screen.frame().content else {
            return;
        };
        let Some(items) = form.items(list) else {
            return;
        };
        let all = &items.items;
        if let Some(at) = all.iter().position(|other| other.key == *item) {
            let words = say!(
                "line-moved",
                line = &all[at].label,
                place = at + 1,
                count = all.len()
            );
            self.effects.push(Effect::Say(Surface::Settings, words));
        }
    }

    // The rules.

    fn rules_read(&mut self, result: Result<Import, String>) {
        if self.seen.edition.limited() {
            self.inform(say!("store-rules-help"));
            return;
        }
        match result {
            Ok(import) => {
                if let Some((window, _)) = &mut self.options {
                    window.preview(import, self.file.settings());
                    self.look_for_apps();
                    self.draw_options();
                }
            }
            Err(problem) => self.rules_failed(say!("rules-not-imported"), problem),
        }
    }

    fn rules_failed(&mut self, title: String, problem: String) {
        match &mut self.options {
            Some((window, _)) => window.fail_with(title, problem),
            None => self.tell(say!("message-detail", title = title, problem = problem)),
        }
        self.draw_options();
    }

    /// Opens the editor for a rule, or for a new one. There is one editor,
    /// and one with changes stays until the user has saved or left them.
    fn open_editor(&mut self, id: Option<&str>) {
        // A notification or a recent link can outlive access to its rule.
        if self.seen.edition.limited() {
            self.open_page_of_options(rules::RULES);
            return;
        }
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
        let editor = Editor::new(rule, self.settings(), &self.seen, self.platform);
        let (content, _) = editor.describe(self.settings(), &self.seen, self.platform);
        if let Some(screen) = Screen::new(Surface::RuleEditor, content) {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
            self.editor = Some((editor, screen));
        }
        self.look_for_shortcuts();
    }

    fn look_for_shortcuts(&mut self) {
        if self.seen.access.no_automations.is_none()
            && let Some((editor, _)) = &mut self.editor
            && editor.wants_shortcuts()
        {
            self.start(Job::ListAutomations);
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
            editor::Wish::Save(rule, above) => return self.save_rule(*rule, above),
            editor::Wish::NameApp(path, by) => self.start(Job::NameApp { path, by }),
            editor::Wish::EditScript => self.open_script(Owner::Rule),
            editor::Wish::AskForTitles => self.start(Job::AskForTitles),
        }
        self.look_for_apps();
        self.look_for_shortcuts();
        if !self.draw_editor()
            && changes_itself(change)
            && let Some((_, screen)) = &self.editor
        {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn save_rule(&mut self, rule: Rule, above: Option<String>) {
        if self.seen.edition.limited() {
            if let Some((editor, _)) = &mut self.editor {
                editor.fail(say!("store-rules-help"));
            }
            self.draw_editor();
            return;
        }
        let mut id = String::new();
        if let Err(error) = self.file.update(|settings| {
            id = put(&mut settings.rules, rule);
            if let Some(other) = &above {
                move_above(&mut settings.rules, &id, other);
            }
        }) {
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
        let mut settings = without_changes(self.settings());
        if owner == Owner::Rule
            && let Some((editor, _)) = &self.editor
        {
            settings.rules = editor.opener(&self.seen).into_iter().collect();
        }
        self.route_with(own_arrival(link), settings);
    }

    // The history.

    /// Writes the links that have opened into the history, if the user wants
    /// that.
    fn keep(&mut self, opened: &[Opened]) {
        if opened.is_empty() || !self.settings().history.keep {
            return;
        }
        let now = self.calendar.now();
        if let Err(error) = kept::add(self.file.store(), now, opened) {
            self.tell(say!("history-not-written", error = error.to_string()));
        }
        self.read_history();
        self.look_for_apps();
        self.draw_history();
    }

    /// Opens the window, or brings the open one to the front.
    fn open_history(&mut self) {
        if self.leaving {
            return;
        }
        self.refresh();
        if self.history.is_none() {
            let history = History::default();
            let (content, _) = history.describe(
                self.file.settings(),
                &self.seen,
                &*self.calendar,
                self.platform,
            );
            self.history = Screen::new(Surface::History, content).map(|screen| (history, screen));
        }
        self.read_history();
        self.look();
        self.draw_history();
        self.show_history_again();
    }

    /// Reads the file for the open window.
    fn read_history(&mut self) {
        if let Some((history, _)) = &mut self.history {
            match kept::read(self.file.store()) {
                Ok(links) => history.set(links),
                Err(error) => history.fail(say!("history-not-read"), error.to_string()),
            }
        }
    }

    fn draw_history(&mut self) -> bool {
        let Some((history, screen)) = &mut self.history else {
            return false;
        };
        let (content, dialog) = history.describe(
            self.file.settings(),
            &self.seen,
            &*self.calendar,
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

    fn show_history_again(&mut self) {
        if let Some((_, screen)) = &self.history {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn dismiss_history(&mut self) {
        let stays = self
            .history
            .as_mut()
            .is_some_and(|(history, _)| history.dismiss());
        if stays {
            self.draw_history();
        } else if self.history.take().is_some() {
            self.effects.push(Effect::Hide(Surface::History));
        }
    }

    fn history_used(&mut self, key: &Key, change: &Change) {
        let Some((history, _)) = &mut self.history else {
            return;
        };
        let store = self.file.store();
        let not_removed = |error: PortError| (not_cleared(), error.to_string());
        let mut result = Ok(());
        match history.used(key, change, self.file.settings(), &self.seen) {
            history::Wish::Nothing => {}
            history::Wish::Remove(ids) => {
                result = kept::remove(store, &ids).map_err(not_removed);
            }
            history::Wish::Clear => {
                result = kept::clear(store).map_err(not_removed);
                self.forget_choices();
            }
            history::Wish::Keep => {
                result = self
                    .file
                    .update(|settings| settings.history.keep = true)
                    .map_err(|error| (options::not_saved(), error.to_string()));
            }
            history::Wish::Copy(text) => self.start(Job::Copy(text)),
            history::Wish::Again(links) => self.open_again(&links),
            history::Wish::OpenIn(link, target) => {
                self.refresh();
                let mut arrival = own_arrival(&link);
                arrival.force.target = Some(target);
                self.route_with(arrival, without_changes(self.settings()));
            }
        }
        if let (Err((title, problem)), Some((history, _))) = (result, &mut self.history) {
            history.fail(title, problem);
        }
        self.read_history();
        self.draw_history();
        self.draw_options();
    }

    /// Sends links the way they went before: with the source of the first
    /// time, through the rules of today. The oldest goes first.
    fn open_again(&mut self, links: &[kept::Entry]) {
        for kept in links.iter().rev() {
            let link = kept.arrived.as_ref().unwrap_or(&kept.link);
            let mut arrival = own_arrival(link.as_str());
            if let Some(source) = &kept.source {
                arrival.source = Source::Known(source.clone());
            }
            self.route(arrival);
        }
    }

    // The log.

    /// Opens the window, or brings the open one to the front.
    fn open_log(&mut self) {
        if self.leaving {
            return;
        }
        if self.log.is_none() {
            let log = Log::new(self.memory.log_explained);
            let content = log.describe(&*self.calendar);
            self.log = Screen::new(Surface::Log, content).map(|screen| (log, screen));
        }
        if let Some((_, screen)) = &self.log {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn logged(&mut self, events: Vec<LinkEvent>) {
        let now = self.calendar.now();
        // The window may have been closed since the link arrived.
        if let Some((log, _)) = &mut self.log {
            for event in events {
                log.add(event, now);
            }
        }
        self.draw_log();
    }

    fn draw_log(&mut self) {
        if let Some((log, screen)) = &mut self.log
            && let Some(frame) = screen.update(log.describe(&*self.calendar), None)
        {
            self.effects.push(Effect::Show(Box::new(frame.clone())));
        }
    }

    fn close_log(&mut self) {
        if self.log.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Log));
        }
    }

    fn log_used(&mut self, key: &Key, change: &Change) {
        let Some((log, _)) = &mut self.log else {
            return;
        };
        match log.used(key, change, &*self.calendar) {
            log::Wish::Nothing => {}
            log::Wish::Copy(text) => self.start(Job::Copy(text)),
            log::Wish::Explained => {
                self.remember(|memory| memory.log_explained = true);
            }
        }
        self.draw_log();
    }

    fn login_changed(&mut self, result: Result<AtLogin, String>) {
        match result {
            Ok(state) => self.seen.at_login = Some(state),
            Err(problem) => {
                let problem = say!("login-not-changed", problem = problem);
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
        self.examine();
        self.draw_windows();
    }

    // The default browser.

    fn claim(&mut self) {
        self.attempt = Attempt::None;
        self.claims = true;
        self.effects.push(Effect::Claim);
        self.draw_windows();
    }

    fn registered(&mut self, result: Result<NextStep, String>) {
        match result {
            Ok(NextStep::Done | NextStep::Consent) => {}
            Ok(NextStep::Settings) => self.attempt = Attempt::InSettings,
            Ok(NextStep::Command(command)) => {
                if !self.has_window() {
                    self.tell(say!("default-run-command", command = &command));
                }
                self.attempt = Attempt::Command(command);
            }
            Err(problem) => self.not_claimed(problem),
        }
        self.start(Job::LookAtDefault);
        self.examine();
        self.draw_windows();
    }

    /// macOS reports an error for https also when the answer to its question
    /// about http has changed both. So the system is asked who gets the links
    /// before a message says that it is not Viareto.
    fn not_claimed(&mut self, problem: String) {
        if self.has_window() {
            self.attempt = Attempt::Failed(problem);
        } else {
            self.unclaimed = Some(problem);
        }
        self.start(Job::LookAtDefault);
        self.draw_windows();
    }

    fn stands(&mut self, standing: Standing) {
        if let Some(now) = &standing.default {
            let is_lost = self.see_role(now);
            if is_lost && self.settings().default_browser.warn {
                self.has_notice = true;
                let notice = registration::notice(&standing);
                self.effects.push(Effect::Notify(notice));
            } else if !self.memory.roles.are_lost() {
                self.withdraw();
            }
        }
        // As with a request, an error does not say who gets the links now.
        if let Some(problem) = self.not_given.take()
            && standing.has_links()
        {
            self.tell_not_given(problem);
        }
        let unclaimed = self.unclaimed.take();
        if standing.is_viareto() == Some(true) {
            self.attempt = Attempt::None;
            // The user is there and has just thought about the links, so a
            // question of the system is no surprise.
            let settings = self.file.settings();
            let has_notices = settings.default_browser.warn || went::has_notices(settings);
            if std::mem::take(&mut self.claims) && has_notices {
                self.effects.push(Effect::AskForNotices);
            }
        } else if let Some(problem) = unclaimed {
            self.tell(say!("default-not-now", problem = problem));
        }
        let has_changed = self.seen.standing != standing;
        self.seen.standing = standing;
        if has_changed {
            self.examine();
        }
        self.draw_tray();
        self.draw_windows();
        self.watch();
    }

    /// Returns whether another app has taken links from Viareto.
    fn see_role(&mut self, now: &DefaultBrowser) -> bool {
        // The user can give the links away with the command-line program, and
        // that is no loss.
        let saved = (!self.forgets).then(|| Memory::read(self.file.store()).roles);
        let gives_back = self.gives_back;
        let mut is_lost = false;
        self.remember(|memory| {
            if let Some(saved) = saved {
                memory.roles = saved;
            }
            is_lost = memory.roles.see(now);
            if gives_back {
                memory.roles.give_up();
            }
        });
        is_lost && !gives_back
    }

    fn withdraw(&mut self) {
        if std::mem::take(&mut self.has_notice) {
            self.effects
                .push(Effect::Withdraw(registration::NOTICE.into()));
        }
    }

    /// The user pressed a notice, or a button of it.
    fn noticed(&mut self, notice: &Key, button: Option<&Key>) {
        if self.leaving {
            return;
        }
        if let Some(kind) = went::kind_of(notice) {
            return self.notice_used(kind, button);
        }
        #[cfg(any(test, paddle))]
        if self.is_update_notice(notice) {
            return self.ask_updater(crate::updates::Wish::Check);
        }
        if notice.as_str() != registration::NOTICE {
            return;
        }
        self.has_notice = false;
        match button.map(Key::as_str) {
            Some(registration::BECOME_DEFAULT) => self.claim(),
            Some(registration::DO_NOT_WARN) => {
                self.change(|settings| settings.default_browser.warn = false);
                self.draw_tray();
                self.draw_options();
            }
            _ => self.open_page_of_options(options::GENERAL),
        }
    }

    /// Who gets the links when Viareto gives them back.
    fn successors(&self) -> DefaultBrowser {
        let primary = self.settings().primary.as_ref();
        let roles = &self.memory.roles;
        roles.successors(primary, &self.seen.browsers)
    }

    /// The user wants to remove Viareto.
    fn give_back(&mut self) {
        let successors = self.successors();
        let https = successors.https.as_ref();
        let mut browsers = self.seen.browsers.iter();
        let path = browsers
            .find(|browser| Some(&browser.id) == https)
            .map(|browser| browser.path.clone());
        self.gives_back = true;
        self.remember(|memory| memory.roles.give_up());
        self.effects.push(Effect::GiveBack { path, successors });
        if self.seen.at_login == Some(AtLogin::On) {
            self.start_at_login(false);
        }
    }

    fn tell_not_given(&mut self, problem: String) {
        let title = say!("give-back-failed");
        match &mut self.options {
            Some((window, _)) => window.fail_with(title, problem),
            None => self.tell(say!("message-detail", title = title, problem = problem)),
        }
    }

    fn gave_back(&mut self) {
        self.gives_back = false;
        self.start(Job::LookAtDefault);
        self.draw_windows();
    }

    fn has_window(&self) -> bool {
        self.options.is_some() || self.welcome.is_some()
    }

    /// While a window says that Viareto is not the default browser, a change
    /// that the user makes elsewhere shows by itself.
    fn watches(&self) -> bool {
        self.has_window() && self.seen.standing.is_viareto() == Some(false)
    }

    fn start_browser(&mut self, place: Place) {
        let arguments = self.settings().arguments_of(&place);
        self.start(Job::Start(place, arguments));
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
        if self.seen.edition.limited() && !self.waiting.is_empty() {
            self.choices_changed();
        }
        self.draw_options();
        self.draw_editor();
        self.draw_history();
        self.draw_welcome();
    }

    // The welcome window.

    /// The first start. The browser that was the default one until now
    /// becomes the primary one.
    fn welcome(&mut self) {
        let default = self.seen.standing.default.as_ref();
        let before = default.and_then(|default| default.https.as_ref());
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
        self.remember(|memory| memory.welcomed = true);
    }

    fn describe_welcome(&self) -> (Content, Option<Dialog>) {
        welcome::describe(
            self.file.settings(),
            &self.seen,
            &self.attempt,
            self.welcome_failed.as_deref(),
            self.platform,
            self.has_tray,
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
            options::Wish::ReadRules { files, tool } => {
                // The settings have the preview.
                self.open_options();
                self.start(Job::ReadRules { files, tool });
                return;
            }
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
        let page = window.page().to_owned();
        self.remember(|memory| memory.settings_page = Some(page));
    }

    /// Changes what is there at the next start. Without the file a window
    /// opens at another page or a note comes once more, which is no reason to
    /// bother the user.
    fn remember(&mut self, change: impl FnOnce(&mut Memory)) {
        let before = self.memory.clone();
        change(&mut self.memory);
        if self.memory != before && !self.forgets {
            let _ = self.memory.write(self.file.store());
        }
    }

    /// Nothing says any more what the user chose for which site.
    fn forget_choices(&mut self) {
        self.remember(|memory| memory.chosen.clear());
    }

    /// The sizes that the windows had last.
    fn sizes(&self) -> Vec<(Surface, Extent)> {
        let known = |surface: Surface| {
            let &(width, height) = self.memory.windows.get(surface.name())?;
            Some((surface, Extent { width, height }))
        };
        Surface::ALL.into_iter().filter_map(known).collect()
    }

    /// Ends the program once every job is done. Links that still wait for a
    /// choice are asked about at the next start.
    fn leave(&mut self) {
        self.leaving = true;
        self.withdraw_links();
        if self.asked.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Picker));
        }
        if self.each.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Waiting));
        }
        if self.options.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Settings));
        }
        self.close_editor();
        self.close_script();
        if self.history.take().is_some() {
            self.effects.push(Effect::Hide(Surface::History));
        }
        self.close_log();
        if self.welcome.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Welcome));
        }
    }
}

/// The alert in front of everything.
#[derive(Debug)]
enum Front {
    /// The messages in the menu.
    Messages,
    /// The links of a notice that the user has pressed.
    Links(Vec<Went>),
}

/// Puts the token before everything that can bring a window to the front.
fn with_token(token: &str, effects: Vec<Effect>) -> Vec<Effect> {
    let mut all = Vec::with_capacity(effects.len());
    for effect in effects {
        let comes_forward = match &effect {
            // The menu itself is no window, but the messages have one.
            Effect::Show(frame) => frame.surface != Surface::TrayMenu || frame.dialog.is_some(),
            Effect::Do(job) => job.starts_a_program(),
            Effect::OpenMenu | Effect::AskDesktop(KeysWish::Assign(_) | KeysWish::Change) => true,
            _ => false,
        };
        if comes_forward {
            all.push(Effect::Pass(token.to_owned()));
        }
        all.push(effect);
    }
    all
}

/// The app of a click, as the shell saw it.
pub fn source(sender: Sender) -> Source {
    match sender {
        Sender::App {
            id,
            name,
            is_certain,
        } => Source::Known(SourceApp {
            id: AppId::new(id),
            name,
            confidence: if is_certain {
                Confidence::Certain
            } else {
                Confidence::Likely
            },
        }),
        Sender::Process(_) => Source::Unknown(say!("sender-no-process")),
        Sender::OtherDevice => Source::Unknown(say!("sender-other-device")),
        Sender::AirDrop => Source::Unknown(say!("sender-airdrop")),
        Sender::Program => Source::Unknown(say!("sender-program")),
        Sender::Unnamed => Source::Unknown(say!("sender-unnamed")),
        Sender::Unknown(why) => Source::Unknown(why),
    }
}

/// A link that Viareto opens for itself.
fn own_arrival(link: &str) -> Arrival {
    Arrival {
        texts: vec![link.to_owned()],
        channel: Channel::Click,
        keys: Availability::Available(Keys::NONE),
        source: Source::Unknown(say!("sender-self")),
        force: Force::default(),
        clicked: true,
        held: None,
    }
}

/// The change, and the mode for a focus session that is on when the user has
/// chosen another one for it.
fn with_session(
    in_session: bool,
    change: impl FnOnce(&mut Settings),
) -> impl FnOnce(&mut Settings) {
    move |settings| {
        let before = settings.session_mode().map(str::to_owned);
        change(settings);
        let after = settings.session_mode().map(str::to_owned);
        if in_session && before != after {
            settings.begin_focus(None, after);
        }
    }
}

/// The settings for a link that has been changed already.
fn without_changes(settings: &Settings) -> Settings {
    let mut settings = settings.clone();
    settings.links.unwrap = false;
    settings.links.expand = false;
    settings.links.clean = false;
    settings.links.run_script = false;
    settings
}

/// Whether a control shows the change on the screen before the application
/// has taken it.
const fn changes_itself(change: &Change) -> bool {
    matches!(
        change,
        Change::Switched(_)
            | Change::Chosen(_)
            | Change::Moved { .. }
            | Change::Removed(_)
            | Change::Recorded(_)
    )
}
