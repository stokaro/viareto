//! What takes time: asking the system, following a short link, starting a
//! browser. None of it runs on the thread of the windows.

use crate::edition::{Choices, Edition};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use viareto_core::checks::{self, Finding, Patient};
use viareto_core::copied;
use viareto_core::event::Listener;
use viareto_core::feature::Platform;
use viareto_core::held::Held;
use viareto_core::import::{self, Here, Setup, Tool};
use viareto_core::link::Link;
use viareto_core::modes::{InForce, Mode};
use viareto_core::ports::{
    App, AtLogin, Availability, Clipboard, DataAccess, DefaultBrowser, Files, Folders, Guesses,
    HeldKeys, LaunchScript, NextStep, PageHosts, Place, Ports, Registration, SourceApps, Startup,
    Store, Surroundings, TitleAccess, Trials, Zone,
};
use viareto_core::report;
use viareto_core::request::{Channel, Force, Keys, Request, Source, SourceApp};
use viareto_core::role;
use viareto_core::route::{Closed, Lost, Opened, Question, Report, Router};
use viareto_core::rules::file::{self, Import};
use viareto_core::rules::{Rule, Rules};
use viareto_core::say;
use viareto_core::scheme::{Command, Refusal};
use viareto_core::script::{self, Ran};
use viareto_core::services::{SERVICES, Service};
use viareto_core::settings::Settings;
use viareto_core::sync::{self, Exchanged, Found, Start};
use viareto_core::target::{AppId, OpenOptions, Target};
use viareto_core::trial;
use viareto_ui_model::SelectedPath;

/// Links on their way in, with what the system said about them.
#[derive(Clone, Debug)]
pub struct Arrival {
    /// The texts as they came: links, or paths of files.
    pub texts: Vec<String>,
    pub channel: Channel,
    pub keys: Availability<Keys>,
    pub source: Source,
    /// What the sender asks for regardless of the rules.
    pub force: Force,
    /// The user has just asked for it, as far as anybody can tell.
    pub clicked: bool,
    /// The page that waits for the answer. It has one link.
    pub held: Option<Held>,
}

/// What came of an arrival.
#[derive(Debug, Default)]
pub struct Routed {
    /// The links that opened.
    pub opened: Vec<Opened>,
    /// The links that a rule kept from opening.
    pub closed: Vec<Closed>,
    /// The links that did not open, and do not wait in the question either.
    pub lost: Vec<Lost>,
    /// How many texts and commands did nothing.
    pub refused: usize,
    pub question: Option<Question>,
    /// A store question can arrive before the first menu inventory.
    pub browsers: Vec<viareto_core::target::Browser>,
    /// As in [`Arrival`].
    pub clicked: bool,
    pub messages: Vec<String>,
}

impl Routed {
    /// Whether everything opened or waits.
    pub fn is_complete(&self) -> bool {
        self.lost.is_empty() && self.refused == 0
    }

    fn add(&mut self, mut report: Report) {
        self.opened.append(&mut report.opened);
        self.closed.append(&mut report.closed);
        self.lost.append(&mut report.lost);
        for notice in report.notices.drain(..) {
            if !self.messages.contains(&notice) {
                self.messages.push(notice);
            }
        }
        let Some(question) = report.question else {
            return;
        };
        match &mut self.question {
            Some(asked) => asked.decisions.extend(question.decisions),
            None => self.question = Some(question),
        }
    }
}

fn router<'a>(
    settings: &'a Settings,
    now: &'a InForce<'a>,
    rules: &'a Rules,
    ports: Ports<'a>,
    platform: Platform,
    listener: Option<&'a dyn Listener>,
) -> Router<'a> {
    Router {
        settings,
        now,
        rules,
        ports,
        platform,
        listener,
    }
}

/// Decides where the links go and opens them, and does what `viareto:` links
/// ask for. A text that is no link becomes a message.
pub fn route(
    arrival: Arrival,
    settings: &Settings,
    (at, zone): (SystemTime, &dyn Zone),
    ports: Ports<'_>,
    platform: Platform,
    listener: Option<&dyn Listener>,
    edition: Edition,
) -> Routed {
    let browsers = if edition != Edition::Full {
        ports.catalog.browsers().unwrap_or_default()
    } else {
        Vec::new()
    };
    let choices = edition.choices(settings, &browsers);
    let view = choices.view(settings);
    let active = view.in_force(at, zone);
    let mut routed = Routed {
        clicked: arrival.clicked,
        ..Routed::default()
    };
    let (mut files, mut links, mut commands) = (Vec::new(), Vec::new(), Vec::new());
    for text in &arrival.texts {
        match Link::from_argument(text) {
            Ok(link) if link.is_own() => commands.push(link),
            Ok(link) if link.is_file() => files.push(link),
            Ok(link) => links.push(link),
            Err(error) => {
                routed.refused += 1;
                routed.messages.push(format!("{text}: {error}"));
            }
        }
    }
    let rules = Rules::compile(&view.rules);
    let router = router(&view, &active, &rules, ports, platform, listener);
    let mut send = |channel, links: Vec<Link>, force| {
        let mut request = Request::new(channel, links);
        request.keys = arrival.keys.clone();
        request.source = arrival.source.clone();
        request.held = arrival.held.clone();
        request.force = force;
        routed.add(choices.deliver(&router, settings, request));
    };
    for (channel, links) in [(arrival.channel, links), (Channel::File, files)] {
        if !links.is_empty() {
            send(channel, links, arrival.force.clone());
        }
    }
    let mut problems = Vec::new();
    for command in &commands {
        let done = match Command::read(command) {
            Ok(Command::Open(opening)) => opening
                .force(settings, ports.catalog, platform)
                .map(|force| send(opening.channel(), opening.links, force))
                .map_err(refused),
            Ok(Command::Start) => router.start().map(drop),
            Err(refusal) => Err(refused(refusal)),
        };
        problems.extend(done.err());
    }
    routed.refused += problems.len();
    for problem in problems {
        if !routed.messages.contains(&problem) {
            routed.messages.push(problem);
        }
    }
    if routed.question.is_some() {
        routed.browsers = browsers;
    }
    routed
}

fn refused(refusal: Refusal) -> String {
    say!("own-link-refused", why = refusal.to_string())
}

/// Opens the links of a question where the user chose, or without asking
/// when nobody can be asked.
pub fn answer(
    question: Question,
    chosen: Option<(&Target, OpenOptions)>,
    settings: &Settings,
    now: &InForce<'_>,
    ports: Ports<'_>,
    platform: Platform,
    listener: Option<&dyn Listener>,
) -> Routed {
    let rules = Rules::compile(&settings.rules);
    let router = router(settings, now, &rules, ports, platform, listener);
    let report = match chosen {
        Some((target, options)) => router.answer(question, target, options),
        None => router.open_without_picker(question),
    };
    let mut routed = Routed::default();
    routed.add(report);
    routed
}

/// Who wants to know the name of an app.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asker {
    Settings,
    Editor,
    /// The editor, for an app that links come from. It takes any app.
    Sources,
}

/// Something the application wants done beside its own thread.
#[derive(Debug)]
pub enum Job {
    /// Looks at the browsers, the registration and the login item, for the
    /// menu and the settings, and at the apps that the rules name.
    Look {
        apps: Vec<AppId>,
    },
    /// Looks at the registration only.
    LookAtDefault,
    /// Asks the system for the explanations in the current language.
    ReadAccess,
    Route {
        edition: Edition,
        arrival: Arrival,
        settings: Box<Settings>,
        /// The log is open and gets the events.
        logged: bool,
    },
    Answer {
        question: Question,
        /// `None` when nobody can be asked.
        chosen: Option<(Target, OpenOptions)>,
        settings: Box<Settings>,
        logged: bool,
    },
    /// Opens the first link in the text on the clipboard.
    OpenCopied {
        edition: Edition,
        settings: Box<Settings>,
        keys: Availability<Keys>,
        logged: bool,
    },
    /// Starts a browser without a link, with the arguments of the user.
    Start(Place, Vec<String>),
    Copy(String),
    /// Opens the system's settings for this kind of data.
    OpenPermissions(DataAccess),
    /// Lets the system ask whether Viareto may read the titles of windows.
    AskForTitles,
    /// The user wants the profiles that Safari has in its menu. The system may
    /// ask then. Afterward it looks at everything again.
    UseMenus {
        apps: Vec<AppId>,
    },
    /// The user has chosen the folder with the profiles of a browser. Afterward
    /// it looks at everything again.
    AllowFolder {
        wanted: PathBuf,
        chosen: SelectedPath,
        apps: Vec<AppId>,
    },
    /// The user has confirmed the folder for the script that starts browsers.
    AddScript {
        chosen: SelectedPath,
        apps: Vec<AppId>,
    },
    ShowScript,
    /// Asks the system to make Viareto the default browser.
    Register,
    /// Takes Viareto out of the system's list of browsers. These get the
    /// links where an app can decide that.
    GiveBack(DefaultBrowser),
    /// Asks the system to start Viareto at login, or not to.
    StartAtLogin(bool),
    /// Looks which app is at this path.
    NameApp {
        path: SelectedPath,
        by: Asker,
    },
    /// Asks for the automations that a rule can run.
    ListAutomations,
    /// Runs a script on a link and opens nothing.
    TryScript {
        script: String,
        link: Link,
        source: Option<SourceApp>,
    },
    /// Does the checks that change nothing.
    Examine {
        settings: Box<Settings>,
        /// Comes back with the answer.
        number: usize,
    },
    /// Opens a link the way other apps do, and waits until it comes back.
    SendTestLink(Box<Settings>),
    /// Writes the report about this computer, for the user to read.
    Report(Box<Settings>),
    /// Lets the browser extension ask, or not any more.
    LetPagesAsk(bool),
    /// Reads files with rules. Without a tool, one file says itself where it
    /// comes from.
    ReadRules {
        files: Vec<SelectedPath>,
        tool: Option<Tool>,
    },
    /// Brings the settings in the folder and those of this computer together.
    Exchange,
    /// Looks what is in a folder before the settings go there.
    LookIntoFolder(Arc<SelectedPath>),
    /// Keeps the settings in this folder from now on.
    UseFolder {
        folder: SelectedPath,
        start: Start,
    },
    /// Writes the rules into a file.
    WriteRules {
        path: SelectedPath,
        rules: Vec<Rule>,
        /// The modes that rules can be limited to.
        modes: Vec<Mode>,
    },
}

impl Job {
    /// Whether the window of a browser can appear.
    pub const fn starts_a_program(&self) -> bool {
        matches!(
            self,
            Job::Route { .. } | Job::Answer { .. } | Job::OpenCopied { .. } | Job::Start(..)
        )
    }
}

/// The answer to one job. Every job gets one.
#[derive(Debug)]
pub enum Outcome {
    Seen(Box<Seen>),
    /// Why the folder that the user has chosen does not help.
    NotAllowed {
        title: String,
        why: String,
    },
    Access(Access),
    Routed(Routed),
    /// The app that opens links now.
    Default(Standing),
    /// What is left to do to become the default browser.
    Registered(Result<NextStep, String>),
    GaveBack(Result<(), String>),
    /// What the system says about the login item after a change.
    AtLogin(Result<AtLogin, String>),
    Named {
        result: Result<App, String>,
        by: Asker,
    },
    Automations(Availability<Vec<String>>),
    Tried(Ran),
    Examined {
        findings: Vec<Finding>,
        number: usize,
    },
    /// What became of the test link.
    Tested(Finding),
    Reported(String),
    RulesRead(Result<Import, String>),
    RulesWritten(Result<(), String>),
    Exchanged(Result<Exchanged, String>),
    FolderSeen {
        folder: Arc<SelectedPath>,
        found: Result<Found, String>,
    },
    /// Where the settings from before are, if others took their place.
    FolderUsed(Result<Option<String>, String>),
    /// Nothing to report but a problem.
    Done(Result<(), String>),
}

/// Which app is the default browser.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    /// `None` when the system does not say it.
    pub default: Option<DefaultBrowser>,
    /// Who gets links instead of Viareto. The window supplies the words.
    pub others: Option<role::Recipients>,
}

impl Standing {
    /// Whether all links come to Viareto, if the system says it.
    pub fn is_viareto(&self) -> Option<bool> {
        self.default.as_ref().map(DefaultBrowser::is_viareto)
    }

    /// Whether some links come to Viareto.
    pub fn has_links(&self) -> bool {
        let default = self.default.as_ref();
        default.is_some_and(|now| now.has_http() || now.has_https())
    }
}

/// Explanations supplied by the system ports. They can depend on the
/// current language. Reading them again never requests a permission.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Access {
    pub language: &'static str,
    pub keys_unknown: Option<String>,
    pub copies_unseen: Option<String>,
    pub fronts_unseen: Option<String>,
    pub no_automations: Option<&'static str>,
}

impl Access {
    fn read(desk: Desk<'_>) -> Self {
        let language = viareto_core::text::language();
        viareto_core::text::speaking(language, || Access {
            language: language.tag,
            keys_unknown: reason(desk.keys.held()),
            copies_unseen: reason(desk.clipboard.shows_copies()),
            fronts_unseen: reason(desk.ports.session.last_used(&[])),
            no_automations: desk.ports.automations.unavailable(),
        })
    }

    pub fn needs_translation(&self) -> bool {
        self.language != viareto_core::text::language().tag
            && (self.keys_unknown.is_some()
                || self.copies_unseen.is_some()
                || self.fronts_unseen.is_some()
                || self.no_automations.is_some())
    }
}

fn reason<T>(answer: Availability<T>) -> Option<String> {
    match answer {
        Availability::Available(_) => None,
        Availability::Unavailable(why) => Some(why.into_owned()),
    }
}

/// What the menu and the settings show of the system.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub edition: Edition,
    /// The offer of the store that sells this edition.
    #[cfg(any(test, sells))]
    pub shop: Box<crate::shop::Shop>,
    /// `None` in an edition that a store or a package manager updates.
    #[cfg(any(test, paddle))]
    pub updates: Option<Box<crate::updates::Updates>>,
    pub browsers: Vec<viareto_core::target::Browser>,
    /// The apps that were looked for, with what was found.
    pub apps: Vec<(AppId, Option<App>)>,
    /// The installed apps of the services that have one, by the service's key.
    pub services: Vec<(&'static str, Vec<App>)>,
    pub standing: Standing,
    /// `None` where Viareto cannot start at login.
    pub at_login: Option<AtLogin>,
    pub access: Access,
    /// Whether Viareto can read the title of the window that a click was in.
    pub titles: TitleAccess,
    /// How often the app of a click is only a guess.
    pub guesses: Guesses,
    /// Whether the system has focus sessions that Viareto can see.
    pub has_focus_sessions: bool,
    /// The packaged Windows application declares itself as a share target.
    pub windows_share: bool,
    /// The files of other link routers, which nobody has read.
    pub setups: Vec<Setup>,
    /// The script that a sandboxed edition starts browsers with.
    pub launch_script: LaunchScript,
    pub problem: Option<String>,
}

impl Seen {
    pub fn choices(&self, settings: &Settings) -> Choices<'_> {
        self.edition.choices(settings, &self.browsers)
    }

    pub fn destinations(&self, settings: &Settings) -> Vec<viareto_core::choice::Choice> {
        if self.edition.limited() {
            self.choices(settings).shown(settings)
        } else {
            viareto_core::choice::all(settings, &self.browsers)
        }
    }

    pub fn shown(&self, settings: &Settings) -> Vec<viareto_core::choice::Choice> {
        self.choices(settings).shown(settings)
    }

    /// The system's error with an explanation in the current language.
    pub fn browser_problem(&self) -> Option<String> {
        self.problem
            .as_ref()
            .map(|error| say!("browsers-not-listed", error = error))
    }

    /// An app that was looked for, if it is installed.
    pub fn app(&self, id: &AppId) -> Option<&App> {
        let mut apps = self.apps.iter();
        apps.find(|(app, _)| app == id)?.1.as_ref()
    }

    /// The installed apps for the links of a service.
    pub fn apps_of(&self, service: &Service) -> &[App] {
        self.services
            .iter()
            .find(|(key, _)| *key == service.key)
            .map_or(&[], |(_, apps)| apps)
    }
}

/// The services a job can use.
#[derive(Clone, Copy)]
pub struct Desk<'a> {
    pub ports: Ports<'a>,
    pub clipboard: &'a dyn Clipboard,
    pub files: &'a dyn Files,
    pub registration: &'a dyn Registration,
    pub startup: &'a dyn Startup,
    pub keys: &'a dyn HeldKeys,
    pub source_apps: &'a dyn SourceApps,
    pub store: &'a dyn Store,
    pub folders: &'a dyn Folders,
    pub surroundings: &'a dyn Surroundings,
    pub trials: &'a dyn Trials,
    pub page_hosts: &'a dyn PageHosts,
    pub windows_share: bool,
    pub platform: Platform,
    /// The moment of the job, which decides about the mode.
    pub now: SystemTime,
    pub zone: &'a dyn Zone,
    /// Gets what happens to the links of a job that is logged.
    pub listener: &'a dyn Listener,
}

impl<'a> Desk<'a> {
    fn patient(self, settings: &'a Settings) -> Patient<'a> {
        Patient {
            settings,
            store: self.store,
            catalog: self.ports.catalog,
            registration: self.registration,
            startup: self.startup,
            sources: self.source_apps,
            keys: self.keys,
            titles: Some(self.ports.titles.access()),
            clipboard: self.clipboard,
            surroundings: self.surroundings,
            page_hosts: self.page_hosts,
            platform: self.platform,
        }
    }
}

/// Does one job.
pub fn run(job: Job, desk: Desk<'_>) -> Outcome {
    let listener = |logged: bool| logged.then_some(desk.listener);
    match job {
        Job::Look { apps } => Outcome::Seen(Box::new(look(apps, desk))),
        Job::LookAtDefault => Outcome::Default(standing(desk)),
        Job::ReadAccess => Outcome::Access(Access::read(desk)),
        Job::Route {
            edition,
            mut arrival,
            settings,
            logged,
        } => {
            trial::take(&mut arrival.texts, &arrival.source, desk.trials);
            Outcome::Routed(route(
                arrival,
                &settings,
                (desk.now, desk.zone),
                desk.ports,
                desk.platform,
                listener(logged),
                edition,
            ))
        }
        Job::Answer {
            question,
            chosen,
            settings,
            logged,
        } => {
            let chosen = chosen
                .as_ref()
                .map(|(target, options)| (target, options.clone()));
            Outcome::Routed(answer(
                question,
                chosen,
                &settings,
                &settings.in_force(desk.now, desk.zone),
                desk.ports,
                desk.platform,
                listener(logged),
            ))
        }
        Job::OpenCopied {
            edition,
            settings,
            keys,
            logged,
        } => {
            let text = match desk.clipboard.text() {
                Ok(text) => text.unwrap_or_default(),
                Err(error) => return Outcome::Done(Err(error.to_string())),
            };
            let Some(link) = copied::link_in(&text) else {
                return Outcome::Done(Err(say!("clipboard-no-link")));
            };
            let arrival = Arrival {
                texts: vec![link.to_string()],
                channel: Channel::Clipboard,
                keys,
                source: Source::Unknown(say!("sender-clipboard")),
                force: Force::default(),
                clicked: true,
                held: None,
            };
            Outcome::Routed(route(
                arrival,
                &settings,
                (desk.now, desk.zone),
                desk.ports,
                desk.platform,
                listener(logged),
                edition,
            ))
        }
        Job::Start(place, arguments) => {
            let options = OpenOptions {
                arguments,
                ..OpenOptions::default()
            };
            let result = desk.ports.launcher.open(&place, &[], &options);
            Outcome::Done(result.map_err(|failure| {
                let why = failure.error.to_string();
                say!("app-not-started", name = place.name(), error = why)
            }))
        }
        Job::Copy(text) => Outcome::Done(
            desk.clipboard
                .set_text(&text)
                .map_err(|error| say!("link-not-copied", error = error.to_string())),
        ),
        Job::OpenPermissions(access) => Outcome::Done(
            desk.ports
                .catalog
                .open_permissions(access)
                .map_err(|error| say!("system-settings-failed", error = error.to_string())),
        ),
        Job::AskForTitles => Outcome::Done(
            desk.ports
                .titles
                .ask_for_access()
                .map_err(|error| say!("system-did-not-ask", error = error.to_string())),
        ),
        Job::UseMenus { apps } => match desk.ports.catalog.use_menus() {
            Ok(()) => Outcome::Seen(Box::new(look(apps, desk))),
            Err(error) => Outcome::Done(Err(say!("did-not-work", error = error.to_string()))),
        },
        Job::AllowFolder {
            wanted,
            chosen,
            apps,
        } => match desk.ports.catalog.allow_folder(&wanted, &chosen) {
            Ok(()) => Outcome::Seen(Box::new(look(apps, desk))),
            Err(error) => Outcome::NotAllowed {
                title: say!("browsers-folder-refused"),
                why: error.to_string(),
            },
        },
        Job::AddScript { chosen, apps } => match desk.ports.catalog.add_launch_script(&chosen) {
            Ok(()) => Outcome::Seen(Box::new(look(apps, desk))),
            Err(error) => Outcome::NotAllowed {
                title: say!("launch-script-not-added"),
                why: error.to_string(),
            },
        },
        Job::ShowScript => Outcome::Done(
            desk.ports
                .catalog
                .show_launch_script()
                .map_err(|error| say!("did-not-work", error = error.to_string())),
        ),
        Job::Register => Outcome::Registered(
            desk.registration
                .request()
                .map_err(|error| error.to_string()),
        ),
        Job::GiveBack(successors) => Outcome::GaveBack(
            desk.registration
                .remove(&successors)
                .map_err(|error| error.to_string()),
        ),
        Job::StartAtLogin(on) => Outcome::AtLogin(
            desk.startup
                .start_at_login(on)
                .map_err(|error| error.to_string()),
        ),
        Job::NameApp { path, by } => Outcome::Named {
            result: match by {
                Asker::Sources => desk
                    .source_apps
                    .source_at(&path)
                    .ok_or_else(|| say!("app-is-helper")),
                Asker::Settings | Asker::Editor => {
                    let app = desk.ports.catalog.app_at(&path);
                    app.ok_or_else(|| say!("app-takes-no-links"))
                }
            },
            by,
        },
        Job::ListAutomations => Outcome::Automations(desk.ports.automations.list()),
        Job::TryScript {
            script,
            link,
            source,
        } => Outcome::Tried(script::run(desk.ports, &script, &link, source.as_ref())),
        Job::Examine { settings, number } => Outcome::Examined {
            findings: checks::examine(desk.patient(&settings)),
            number,
        },
        Job::SendTestLink(settings) => Outcome::Tested(checks::send_test_link(
            desk.patient(&settings),
            desk.ports.launcher,
            desk.trials,
        )),
        Job::Report(settings) => {
            Outcome::Reported(report::Report::about(desk.patient(&settings)).text())
        }
        Job::LetPagesAsk(on) => Outcome::Done(let_pages_ask(on, desk)),
        Job::ReadRules { files, tool } => Outcome::RulesRead(read_rules(&files, tool, desk)),
        Job::Exchange => {
            let exchanged = sync::exchange(desk.store, desk.folders, desk.now);
            Outcome::Exchanged(exchanged.map_err(|error| error.to_string()))
        }
        Job::LookIntoFolder(folder) => {
            let found = sync::look(desk.folders, &folder);
            let found = found.map_err(|error| format!("{error}."));
            Outcome::FolderSeen { folder, found }
        }
        Job::UseFolder { folder, start } => {
            let (store, platform) = (desk.store, desk.platform);
            let kept = sync::begin(store, desk.folders, &folder, platform, start, desk.now);
            Outcome::FolderUsed(kept.map_err(|error| format!("{error}.")))
        }
        Job::WriteRules { path, rules, modes } => Outcome::RulesWritten(
            desk.files
                .write(&path, &file::write(&rules, &modes, Some(desk.platform)))
                .map_err(|error| {
                    let file = path.display().to_string();
                    say!("file-not-written", file = file, error = error.to_string())
                }),
        ),
    }
}

fn let_pages_ask(on: bool, desk: Desk<'_>) -> Result<(), String> {
    if !on {
        let removed = desk.page_hosts.remove();
        return removed.map(drop).map_err(|error| error.to_string());
    }
    let browsers = desk.ports.catalog.browsers();
    let browsers = browsers.map_err(|error| error.to_string())?;
    // The diagnostics say which browser cannot, and why.
    desk.page_hosts.set(&browsers);
    Ok(())
}

fn read_rules(
    paths: &[SelectedPath],
    tool: Option<Tool>,
    desk: Desk<'_>,
) -> Result<Import, String> {
    let name = |path: &Path| path.file_name().unwrap_or(path.as_os_str()).to_owned();
    let mut contents = Vec::with_capacity(paths.len());
    for path in paths {
        let content = desk.files.read(path, file::MOST_BYTES);
        contents.push(content.map_err(|error| {
            let file = name(path).display().to_string();
            say!("file-not-read", file = file, error = error.to_string())
        })?);
    }
    let first = contents.first().map(Vec::as_slice).unwrap_or_default();
    let Some(tool) = tool.or_else(|| import::guess(first)) else {
        return file::read(first).map_err(|problem| problem.to_string());
    };
    let browsers = desk.ports.catalog.browsers();
    let browsers =
        browsers.map_err(|error| say!("browsers-not-listed", error = error.to_string()))?;
    let here = Here {
        browsers: &browsers,
        catalog: desk.ports.catalog,
        platform: desk.platform,
    };
    import::read(tool, &contents, here).map_err(|why| {
        let names: Vec<String> = paths
            .iter()
            .map(|path| name(path).display().to_string())
            .collect();
        let files = names.join(&say!("list-and"));
        say!("file-not-read", file = files, error = why)
    })
}

fn standing(desk: Desk<'_>) -> Standing {
    let status = desk.registration.status().ok();
    match status.and_then(Availability::available) {
        Some(status) => Standing {
            others: role::recipients(&status, desk.ports.catalog),
            default: Some(status),
        },
        None => Standing::default(),
    }
}

fn look(apps: Vec<AppId>, desk: Desk<'_>) -> Seen {
    desk.ports.catalog.look_into_menus();
    let (browsers, problem) = match desk.ports.catalog.browsers() {
        Ok(browsers) => (browsers, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let at_login = desk
        .startup
        .at_login()
        .ok()
        .and_then(Availability::available);
    let apps = apps.into_iter().map(|id| {
        let app = desk.ports.catalog.app(&id);
        (id, app)
    });
    let services = SERVICES
        .iter()
        .filter(|service| service.has_app(desk.platform))
        .map(|service| {
            let apps = service.apps(desk.platform, desk.ports.catalog);
            (service.key, apps)
        });
    Seen {
        edition: Edition::Full,
        #[cfg(any(test, sells))]
        shop: Box::default(),
        #[cfg(any(test, paddle))]
        updates: None,
        browsers,
        apps: apps.collect(),
        services: services.collect(),
        standing: standing(desk),
        at_login,
        access: Access::read(desk),
        titles: desk.ports.titles.access(),
        guesses: desk.source_apps.guesses(),
        windows_share: desk.windows_share,
        has_focus_sessions: matches!(
            desk.ports.session.focus_session(),
            Availability::Available(_)
        ),
        setups: desk.files.setups(),
        launch_script: desk.ports.catalog.launch_script(),
        problem,
    }
}
