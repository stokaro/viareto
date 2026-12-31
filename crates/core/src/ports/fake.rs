//! In-memory ports for tests. Each one records what it was asked and answers
//! what the test put in.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{
    Answer, App, Aside, AtLogin, Automations, Availability, Calendar, Catalog, Clipboard, Clock,
    Copies, DataAccess, DefaultBrowser, Files, Folders, Guesses, HeldKeys, LaunchScript, Launcher,
    Machine, Network, NetworkError, NextStep, NotOpened, PageHosts, PickerPlace, Place, PortError,
    Ports, Reach, Record, Registered, Registration, ScriptEngine, ScriptError, ScriptInput,
    ScriptOutput, Session, SourceApps, Stamp, Startup, Store, Surroundings, TitleAccess, Trials,
    WindowTitles,
};
use crate::automation::Context;
use crate::import::Setup;
use crate::link::Link;
use crate::request::{Keys, Source};
use crate::target::{
    AppId, AutomationTarget, Browser, Capabilities, Container, Family, OpenOptions, Profile,
    ProfileId, ProfilesUnknown, Workspace, Workspaces,
};
use crate::trial::{Receipt, Trial};

/// A browser of this family with everything the family can do.
pub fn browser(id: &str, name: &str, family: Family) -> Browser {
    let full = matches!(family, Family::Chromium | Family::Firefox);
    Browser {
        id: id.into(),
        name: name.to_owned(),
        family,
        capabilities: Capabilities {
            profiles: full,
            private_window: full,
            new_window: full,
            background: family != Family::Chromium,
            app_window: family == Family::Chromium,
            arguments: full,
        },
        path: PathBuf::from(format!("/Applications/{name}.app")),
        is_browser: true,
        profiles: Vec::new(),
        data: None,
        profiles_unknown: None,
        closed_containers: false,
        entry: None,
    }
}

pub fn app(id: &str, name: &str) -> App {
    App {
        id: id.into(),
        name: name.to_owned(),
        path: PathBuf::from(format!("/Applications/{name}.app")),
        is_web_app: false,
        workspaces: Workspaces::None,
    }
}

/// The app of a service with workspaces.
pub fn slack(workspaces: &[(&str, &str, &str)]) -> App {
    let known = workspaces.iter().map(|(id, domain, name)| Workspace {
        id: (*id).to_owned(),
        domain: (*domain).to_owned(),
        name: (*name).to_owned(),
    });
    App {
        workspaces: Workspaces::Known(known.collect()),
        ..app("slack", "Slack")
    }
}

pub fn profile(id: &str, name: &str) -> Profile {
    Profile {
        id: ProfileId::new(id),
        name: name.to_owned(),
        picture: None,
        container: None,
    }
}

/// A container of Firefox in this profile.
pub fn container(profile: &str, number: u32, name: &str, color: &str) -> Profile {
    Profile {
        id: ProfileId::new(profile).with_container(number),
        name: name.to_owned(),
        picture: None,
        container: Some(Container {
            number,
            name: name.to_owned(),
            color: color.to_owned(),
            icon: "briefcase".to_owned(),
        }),
    }
}

/// One launch the core asked for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Launched {
    pub place: String,
    pub links: Vec<String>,
    pub options: OpenOptions,
}

type ScriptFn = Box<dyn Fn(ScriptInput<'_>) -> ScriptOutput>;

/// A whole system in memory.
pub struct FakeSystem {
    pub browsers: RefCell<Vec<Browser>>,
    pub browser_reads: Cell<usize>,
    pub apps: RefCell<Vec<App>>,
    /// Which app takes links with a scheme of its own.
    pub schemes: RefCell<Vec<(String, AppId)>>,
    /// Browsers and apps that are installed and do not start.
    pub broken: RefCell<Vec<AppId>>,
    /// The extension opens no container, although it is there.
    pub no_containers: Cell<bool>,
    /// Apps that fail after this many links.
    pub breaks_after: RefCell<Vec<(AppId, usize)>>,
    pub launched: RefCell<Vec<Launched>>,
    pub handed_over: RefCell<Vec<String>>,
    /// The automations that ran, with what they got.
    pub automations: RefCell<Vec<(String, Context)>>,
    /// This edition cannot run automations, even if the system can list them.
    pub no_automations: Cell<Option<&'static str>>,
    /// What the user can choose from.
    pub shortcuts: RefCell<Availability<Vec<String>>>,
    /// The last permission page opened in the system's settings.
    pub permissions: Cell<Option<DataAccess>>,
    /// The script of a sandboxed edition.
    pub launch_script: RefCell<LaunchScript>,
    /// The profiles in the folder of a browser that the user has to choose.
    pub behind_folder: RefCell<Vec<Profile>>,
    /// What Safari has in its menu, and whether the system lets Viareto look.
    pub menu: RefCell<(Vec<Profile>, bool)>,
    /// The menu of Safari does not answer a link.
    pub no_menu: Cell<bool>,
    pub locked: RefCell<Availability<bool>>,
    pub running: RefCell<Availability<Vec<AppId>>>,
    /// The last one first.
    pub last_used: RefCell<Availability<Vec<AppId>>>,
    pub focus_session: RefCell<Availability<bool>>,
    pub keys: RefCell<Availability<Keys>>,
    pub source: RefCell<Source>,
    pub guesses: Cell<Guesses>,
    /// The title of the window in front.
    pub title: RefCell<Availability<String>>,
    pub titles: Cell<TitleAccess>,
    /// How often somebody read a title.
    pub titles_read: Cell<usize>,
    /// What the network answers for a link. Every other link fails.
    pub answers: RefCell<BTreeMap<String, Result<Answer, NetworkError>>>,
    pub asked: RefCell<Vec<String>>,
    pub script: RefCell<ScriptFn>,
    pub now: Cell<Duration>,
    /// How far the clock moves whenever it is read.
    pub tick: Cell<Duration>,
    pub clipboard: RefCell<Option<String>>,
    /// Why the clipboard takes nothing.
    pub clipboard_shut: Cell<Option<&'static str>>,
    /// What is on the clipboard came there after the last look at it.
    pub has_new_copy: Cell<bool>,
    /// What is on the clipboard is marked as a secret.
    pub copy_is_secret: Cell<bool>,
    /// Why nobody sees what the user copies.
    pub copies_unseen: Cell<Option<&'static str>>,
    /// The files. Nothing can be written below `/read-only`.
    pub files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    /// The files of other routers.
    pub setups: RefCell<Vec<Setup>>,
    /// The browsers whose extension can ask.
    pub page_hosts: RefCell<Vec<AppId>>,
    /// Why the first one cannot.
    pub no_page_host: RefCell<Option<String>>,
    pub default_browser: RefCell<Availability<DefaultBrowser>>,
    pub at_login: RefCell<Availability<AtLogin>>,
    /// What a change of `at_login` ends with instead of what was asked.
    pub refuses_login: RefCell<Option<Result<AtLogin, PortError>>>,
    pub registered: RefCell<Availability<Registered>>,
    pub takes_own_links: RefCell<Availability<bool>>,
    pub reach: RefCell<Reach>,
    pub picker: RefCell<Availability<PickerPlace>>,
    /// The tests that somebody waits for, with what has arrived.
    pub trials: RefCell<Vec<(Trial, Option<Receipt>)>>,
    /// A test link that opens arrives, from the app in `source`.
    pub delivers: Cell<bool>,
}

impl Default for FakeSystem {
    fn default() -> FakeSystem {
        FakeSystem {
            browsers: RefCell::default(),
            browser_reads: Cell::default(),
            apps: RefCell::default(),
            schemes: RefCell::default(),
            broken: RefCell::default(),
            no_containers: Cell::default(),
            breaks_after: RefCell::default(),
            launched: RefCell::default(),
            handed_over: RefCell::default(),
            automations: RefCell::default(),
            no_automations: Cell::default(),
            shortcuts: RefCell::new(Availability::unavailable("a program is typed")),
            permissions: Cell::default(),
            launch_script: RefCell::default(),
            behind_folder: RefCell::default(),
            menu: RefCell::default(),
            no_menu: Cell::default(),
            locked: RefCell::new(Availability::Available(false)),
            running: RefCell::new(Availability::Available(Vec::new())),
            last_used: RefCell::new(Availability::Available(Vec::new())),
            focus_session: RefCell::new(Availability::unavailable("a fake")),
            keys: RefCell::new(Availability::Available(Keys::NONE)),
            source: RefCell::new(Source::Unknown("a fake".to_owned())),
            guesses: Cell::default(),
            title: RefCell::new(Availability::Available("Untitled".to_owned())),
            titles: Cell::default(),
            titles_read: Cell::default(),
            answers: RefCell::default(),
            asked: RefCell::default(),
            script: RefCell::new(Box::new(|_| ScriptOutput::failed(ScriptError::Unavailable))),
            now: Cell::default(),
            tick: Cell::default(),
            clipboard: RefCell::default(),
            clipboard_shut: Cell::default(),
            copies_unseen: Cell::default(),
            has_new_copy: Cell::default(),
            copy_is_secret: Cell::default(),
            files: RefCell::default(),
            setups: RefCell::default(),
            page_hosts: RefCell::default(),
            no_page_host: RefCell::default(),
            default_browser: RefCell::new(Availability::Available(DefaultBrowser::default())),
            at_login: RefCell::new(Availability::Available(AtLogin::Off)),
            refuses_login: RefCell::default(),
            registered: RefCell::new(Availability::Available(Registered::Yes)),
            takes_own_links: RefCell::new(Availability::Available(true)),
            reach: RefCell::new(Reach::Answers),
            picker: RefCell::new(Availability::Available(PickerPlace::AtPointer)),
            trials: RefCell::default(),
            delivers: Cell::new(true),
        }
    }
}

impl FakeSystem {
    /// A system with Firefox, Chrome with two profiles, and Safari.
    pub fn with_browsers() -> FakeSystem {
        let system = FakeSystem::default();
        let mut chrome = browser("chrome", "Chrome", Family::Chromium);
        chrome.profiles = vec![profile("Default", "Home"), profile("Profile 1", "Work")];
        *system.browsers.borrow_mut() = vec![
            browser("firefox", "Firefox", Family::Firefox),
            chrome,
            browser("safari", "Safari", Family::Safari),
        ];
        system
    }

    pub fn ports(&self) -> Ports<'_> {
        Ports {
            catalog: self,
            launcher: self,
            automations: self,
            clipboard: self,
            session: self,
            titles: self,
            network: self,
            scripts: self,
            clock: self,
        }
    }

    pub fn redirect(&self, from: &str, to: &str) {
        self.answers
            .borrow_mut()
            .insert(from.to_owned(), Ok(Answer::Redirect(to.to_owned())));
    }

    /// Replaces the script engine. The function gets the script and the link
    /// and returns the new link.
    pub fn script_engine(&self, engine: impl Fn(ScriptInput<'_>) -> ScriptOutput + 'static) {
        *self.script.borrow_mut() = Box::new(engine);
    }

    /// The places and links of every launch, for a short comparison.
    pub fn opened(&self) -> Vec<(String, Vec<String>)> {
        self.launched
            .borrow()
            .iter()
            .map(|launched| (launched.place.clone(), launched.links.clone()))
            .collect()
    }
}

impl Catalog for FakeSystem {
    fn browsers(&self) -> Result<Vec<Browser>, PortError> {
        self.browser_reads.set(self.browser_reads.get() + 1);
        Ok(self.browsers.borrow().clone())
    }

    fn app(&self, id: &AppId) -> Option<App> {
        self.apps.borrow().iter().find(|app| &app.id == id).cloned()
    }

    fn app_at(&self, path: &Path) -> Option<App> {
        let apps = self.apps.borrow();
        apps.iter().find(|app| app.path == path).cloned()
    }

    fn apps_for(&self, scheme: &str) -> Vec<App> {
        let schemes = self.schemes.borrow();
        let taking = schemes.iter().filter(|(taken, _)| taken == scheme);
        taking.filter_map(|(_, id)| self.app(id)).collect()
    }

    fn open_permissions(&self, access: DataAccess) -> Result<(), PortError> {
        self.permissions.set(Some(access));
        Ok(())
    }

    fn allow_folder(&self, wanted: &Path, chosen: &Path) -> Result<(), PortError> {
        if wanted != chosen {
            return Err(PortError::new("another folder"));
        }
        let mut browsers = self.browsers.borrow_mut();
        for browser in browsers.iter_mut().filter(|browser| {
            browser.profiles_unknown == Some(ProfilesUnknown::NotChosen)
                && browser.data.as_deref() == Some(wanted)
        }) {
            browser.profiles_unknown = None;
            browser.profiles.clone_from(&self.behind_folder.borrow());
        }
        Ok(())
    }

    fn launch_script(&self) -> LaunchScript {
        self.launch_script.borrow().clone()
    }

    fn add_launch_script(&self, chosen: &Path) -> Result<(), PortError> {
        let mut script = self.launch_script.borrow_mut();
        match &*script {
            LaunchScript::Missing(folder) | LaunchScript::Changed(folder) if folder == chosen => {}
            _ => return Err(PortError::new("another folder")),
        }
        *script = LaunchScript::Ready(chosen.to_owned());
        for browser in self.browsers.borrow_mut().iter_mut() {
            browser.capabilities.arguments = true;
            browser.capabilities.profiles = true;
        }
        Ok(())
    }

    fn show_launch_script(&self) -> Result<(), PortError> {
        // The user deletes it there.
        let mut script = self.launch_script.borrow_mut();
        if let LaunchScript::Ready(folder) | LaunchScript::Changed(folder) = &*script {
            *script = LaunchScript::Missing(folder.clone());
        }
        Ok(())
    }

    fn use_menus(&self) -> Result<(), PortError> {
        let (profiles, is_allowed) = self.menu.borrow().clone();
        let mut browsers = self.browsers.borrow_mut();
        for safari in browsers
            .iter_mut()
            .filter(|browser| browser.family == Family::Safari)
        {
            safari.capabilities.profiles = true;
            safari.capabilities.private_window = is_allowed;
            safari.profiles_unknown = (!is_allowed).then_some(ProfilesUnknown::MenuNotPermitted);
            if is_allowed {
                safari.profiles.clone_from(&profiles);
            }
        }
        Ok(())
    }
}

impl Launcher for FakeSystem {
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened> {
        if self.broken.borrow().contains(place.app_id()) {
            return Err(PortError::new("it does not start").into());
        }
        if self.no_containers.get() && place.in_container().is_some() {
            return Err(PortError::new("nobody answered").into());
        }
        let is_plain = matches!(place, Place::Browser { profile: None, .. });
        if self.no_menu.get() && !is_plain && place.app_id().as_str() == "safari" {
            return Err(PortError::new("its menu does not answer").into());
        }
        let limit = self
            .breaks_after
            .borrow()
            .iter()
            .find(|(app, _)| app == place.app_id())
            .map(|&(_, limit)| limit)
            .filter(|&limit| limit < links.len());
        let links = &links[..limit.unwrap_or(links.len())];
        self.launched.borrow_mut().push(Launched {
            place: place.name(),
            links: links.iter().map(ToString::to_string).collect(),
            options: options.clone(),
        });
        match limit {
            Some(opened) => Err(NotOpened {
                opened,
                error: PortError::new("it stopped"),
            }),
            None => Ok(()),
        }
    }

    fn open_with_handler(&self, link: &Link) -> Result<(), PortError> {
        self.handed_over.borrow_mut().push(link.to_string());
        if self.delivers.get()
            && let Some(trial) = Trial::of(link.as_str())
        {
            let source = self.source.borrow().clone();
            self.arrived(&trial, &Receipt { source });
        }
        Ok(())
    }
}

impl Automations for FakeSystem {
    fn unavailable(&self) -> Option<&'static str> {
        self.no_automations.get()
    }

    fn run(&self, automation: &AutomationTarget, context: &Context) -> Result<(), PortError> {
        if let Some(why) = self.unavailable() {
            return Err(PortError::new(why));
        }
        let ran = (automation.run.clone(), context.clone());
        self.automations.borrow_mut().push(ran);
        if self.broken.borrow().contains(&AppId::new(&automation.run)) {
            return Err(PortError::new("it ended with exit code 3"));
        }
        Ok(())
    }

    fn list(&self) -> Availability<Vec<String>> {
        self.shortcuts.borrow().clone()
    }
}

fn those_of(told: &Availability<Vec<AppId>>, apps: &[AppId]) -> Availability<Vec<AppId>> {
    match told {
        Availability::Available(told) => {
            let told = told.iter().filter(|app| apps.contains(app));
            Availability::Available(told.cloned().collect())
        }
        Availability::Unavailable(why) => Availability::Unavailable(why.clone()),
    }
}

impl Session for FakeSystem {
    fn is_locked(&self) -> Availability<bool> {
        self.locked.borrow().clone()
    }

    fn running(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        those_of(&self.running.borrow(), apps)
    }

    fn last_used(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        those_of(&self.last_used.borrow(), apps)
    }

    fn focus_session(&self) -> Availability<bool> {
        self.focus_session.borrow().clone()
    }
}

impl WindowTitles for FakeSystem {
    fn title(&self, _source: &Source) -> Availability<String> {
        self.titles_read.set(self.titles_read.get() + 1);
        self.title.borrow().clone()
    }

    fn access(&self) -> TitleAccess {
        self.titles.get()
    }

    fn ask_for_access(&self) -> Result<(), PortError> {
        self.titles.set(TitleAccess::Open);
        Ok(())
    }
}

impl HeldKeys for FakeSystem {
    fn held(&self) -> Availability<Keys> {
        self.keys.borrow().clone()
    }
}

impl SourceApps for FakeSystem {
    fn source(&self, _process: Option<u32>) -> Source {
        self.source.borrow().clone()
    }

    fn source_at(&self, path: &Path) -> Option<App> {
        self.app_at(path)
    }

    fn guesses(&self) -> Guesses {
        self.guesses.get()
    }
}

impl Network for FakeSystem {
    fn ask(&self, link: &Link, _: Duration) -> Result<Answer, NetworkError> {
        self.asked.borrow_mut().push(link.to_string());
        self.answers
            .borrow()
            .get(link.as_str())
            .cloned()
            .unwrap_or_else(|| Err(NetworkError::Failed("no such host".to_owned())))
    }
}

impl ScriptEngine for FakeSystem {
    fn run(&self, input: ScriptInput<'_>) -> ScriptOutput {
        (self.script.borrow())(input)
    }
}

impl Clock for FakeSystem {
    fn now(&self) -> Duration {
        self.now.set(self.now.get() + self.tick.get());
        self.now.get()
    }
}

impl Files for FakeSystem {
    fn read(&self, path: &Path, most: usize) -> Result<Vec<u8>, PortError> {
        let files = self.files.borrow();
        let content = files
            .get(path)
            .ok_or_else(|| PortError::new("no such file"))?;
        Ok(content.iter().copied().take(most + 1).collect())
    }

    fn write(&self, path: &Path, content: &[u8]) -> Result<(), PortError> {
        if path.starts_with("/read-only") {
            return Err(PortError::new("read-only"));
        }
        let mut files = self.files.borrow_mut();
        files.insert(path.to_owned(), content.to_owned());
        Ok(())
    }

    fn setups(&self) -> Vec<Setup> {
        self.setups.borrow().clone()
    }
}

impl FakeSystem {
    /// The user copies a text in another app.
    pub fn copy(&self, text: &str) {
        *self.clipboard.borrow_mut() = Some(text.to_owned());
        self.has_new_copy.set(true);
    }
}

impl Copies for &FakeSystem {
    fn wait(&mut self) -> Result<(), PortError> {
        Ok(())
    }

    fn tidy(&mut self, tidy: &dyn Fn(&str) -> Option<String>) -> Result<bool, PortError> {
        if !self.has_new_copy.take() || self.copy_is_secret.get() {
            return Ok(false);
        }
        let mut text = self.clipboard.borrow_mut();
        let new = text.as_deref().and_then(tidy);
        let has_changed = new.is_some();
        if has_changed {
            *text = new;
        }
        Ok(has_changed)
    }
}

impl Clipboard for FakeSystem {
    fn text(&self) -> Result<Option<String>, PortError> {
        Ok(self.clipboard.borrow().clone())
    }

    fn set_text(&self, text: &str) -> Result<(), PortError> {
        if let Some(why) = self.clipboard_shut.get() {
            return Err(PortError::new(why));
        }
        *self.clipboard.borrow_mut() = Some(text.to_owned());
        Ok(())
    }

    fn shows_copies(&self) -> Availability<()> {
        match self.copies_unseen.get() {
            Some(why) => Availability::unavailable(why),
            None => Availability::Available(()),
        }
    }
}

impl Registration for FakeSystem {
    fn status(&self) -> Result<Availability<DefaultBrowser>, PortError> {
        Ok(self.default_browser.borrow().clone())
    }

    fn registered(&self) -> Result<Availability<Registered>, PortError> {
        Ok(self.registered.borrow().clone())
    }

    fn takes_own_links(&self) -> Result<Availability<bool>, PortError> {
        Ok(self.takes_own_links.borrow().clone())
    }

    fn request(&self) -> Result<NextStep, PortError> {
        Ok(NextStep::Consent)
    }

    fn remove(&self, successors: &DefaultBrowser) -> Result<(), PortError> {
        *self.default_browser.borrow_mut() = Availability::Available(successors.clone());
        Ok(())
    }
}

impl Surroundings for FakeSystem {
    fn resident(&self) -> Reach {
        self.reach.borrow().clone()
    }

    fn machine(&self) -> Machine {
        Machine {
            name: "Test System 1".to_owned(),
            architecture: "none".to_owned(),
            desktop: None,
        }
    }

    fn picker(&self) -> Availability<PickerPlace> {
        self.picker.borrow().clone()
    }
}

impl PageHosts for FakeSystem {
    fn set(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)> {
        let ids = browsers.iter().map(|browser| browser.id.clone());
        *self.page_hosts.borrow_mut() = ids.collect();
        self.look(browsers)
    }

    fn look(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)> {
        let has = |browser: &Browser| match self.page_hosts.borrow().contains(&browser.id) {
            true => Ok(()),
            false => Err("nothing is there".to_owned()),
        };
        let can = |browser: &&Browser| matches!(browser.family, Family::Chromium | Family::Firefox);
        let browsers = browsers.iter().filter(can).enumerate();
        let answer = browsers.map(|(at, browser)| {
            let why = self.no_page_host.borrow().clone().filter(|_| at == 0);
            (browser.name.clone(), why.map_or_else(|| has(browser), Err))
        });
        answer.collect()
    }

    fn remove(&self) -> Result<Vec<String>, PortError> {
        let removed = std::mem::take(&mut *self.page_hosts.borrow_mut());
        Ok(removed.iter().map(ToString::to_string).collect())
    }
}

impl Trials for FakeSystem {
    fn begin(&self) -> Result<Trial, PortError> {
        let trial = Trial::new([self.trials.borrow().len().to_le_bytes()[0]; 16]);
        self.trials.borrow_mut().push((trial.clone(), None));
        Ok(trial)
    }

    fn arrived(&self, trial: &Trial, receipt: &Receipt) -> bool {
        let mut trials = self.trials.borrow_mut();
        let waiting = trials.iter_mut().find(|(waiting, _)| waiting == trial);
        waiting
            .map(|(_, arrived)| *arrived = Some(receipt.clone()))
            .is_some()
    }

    fn wait(&self, trial: &Trial, _: Duration) -> Option<Receipt> {
        let trials = self.trials.borrow();
        let (_, arrived) = trials.iter().find(|(waiting, _)| waiting == trial)?;
        arrived.clone()
    }

    fn end(&self, trial: &Trial) {
        self.trials
            .borrow_mut()
            .retain(|(waiting, _)| waiting != trial);
    }
}

impl Startup for FakeSystem {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError> {
        Ok(self.at_login.borrow().clone())
    }

    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError> {
        let asked = if on { AtLogin::On } else { AtLogin::Off };
        let state = self.refuses_login.borrow().clone().unwrap_or(Ok(asked))?;
        *self.at_login.borrow_mut() = Availability::Available(state);
        Ok(state)
    }
}

/// Files in memory. A copy has the same files.
#[derive(Clone, Default)]
pub struct FakeStore {
    pub files: Rc<RefCell<BTreeMap<String, Vec<u8>>>>,
    pub writes: Rc<Cell<u32>>,
    /// Every write fails with this.
    pub refuse_writes: Rc<RefCell<Option<String>>>,
}

impl FakeStore {
    pub fn with_settings(content: &str) -> FakeStore {
        let store = FakeStore::default();
        store
            .files
            .borrow_mut()
            .insert(Record::Settings.file_name().to_owned(), content.into());
        store
    }

    pub fn content(&self, record: Record) -> Option<String> {
        let files = self.files.borrow();
        let content = files.get(record.file_name())?;
        Some(String::from_utf8(content.clone()).expect("a test stores text"))
    }
}

impl Store for FakeStore {
    fn read(&self, record: Record) -> Result<Option<Vec<u8>>, PortError> {
        Ok(self.files.borrow().get(record.file_name()).cloned())
    }

    fn replace(&self, record: Record, content: &[u8]) -> Result<(), PortError> {
        if let Some(why) = &*self.refuse_writes.borrow() {
            return Err(PortError::new(why.clone()));
        }
        self.writes.set(self.writes.get() + 1);
        self.files
            .borrow_mut()
            .insert(record.file_name().to_owned(), content.to_vec());
        Ok(())
    }

    fn set_aside(&self, record: Record, why: Aside) -> Result<String, PortError> {
        let suffix = why.suffix().trim_end_matches('-');
        let name = format!("{}{suffix}", record.file_name());
        let mut files = self.files.borrow_mut();
        if let Some(content) = files.remove(record.file_name()) {
            files.insert(name.clone(), content);
        }
        Ok(name)
    }

    fn stamp(&self, record: Record) -> Option<Stamp> {
        let files = self.files.borrow();
        let content = files.get(record.file_name())?;
        Some(Stamp(String::from_utf8_lossy(content).into_owned()))
    }

    fn exclusive(&self, work: &mut dyn FnMut() -> Result<(), PortError>) -> Result<(), PortError> {
        work()
    }

    fn remove(&self, record: Record) -> Result<(), PortError> {
        self.files.borrow_mut().remove(record.file_name());
        Ok(())
    }

    fn remove_all(&self) -> Result<Vec<String>, PortError> {
        let files = std::mem::take(&mut *self.files.borrow_mut());
        Ok(files.into_keys().collect())
    }
}

/// A folder that several stores share. A copy is the same folder.
#[derive(Clone, Default)]
pub struct FakeFolder {
    pub content: Rc<RefCell<Option<Vec<u8>>>>,
    /// Why nobody can get to it.
    pub gone: Rc<RefCell<Option<String>>>,
    pub writes: Rc<Cell<u32>>,
    /// The number of the computer that asks for one.
    pub computer: Rc<RefCell<String>>,
}

impl Folders for FakeFolder {
    fn read(&self, _: &Path) -> Result<Option<Vec<u8>>, PortError> {
        match &*self.gone.borrow() {
            Some(why) => Err(PortError::new(why.clone())),
            None => Ok(self.content.borrow().clone()),
        }
    }

    fn create(&self, folder: &Path, content: &[u8]) -> Result<(), PortError> {
        if self.content.borrow().is_some() {
            return Err(PortError::new(crate::say!("shared-changed")));
        }
        self.replace(folder, content)
    }

    fn replace(&self, _: &Path, content: &[u8]) -> Result<(), PortError> {
        if let Some(why) = &*self.gone.borrow() {
            return Err(PortError::new(why.clone()));
        }
        self.writes.set(self.writes.get() + 1);
        *self.content.borrow_mut() = Some(content.to_vec());
        Ok(())
    }

    fn new_computer(&self) -> Result<String, PortError> {
        Ok(self.computer.borrow().clone())
    }
}

/// A number with a chosen separator, or no answer.
pub struct FakeNumbers(pub Option<char>);

impl super::Numbers for FakeNumbers {
    fn integer(&self, value: u64) -> Option<String> {
        let separator = self.0?;
        let mut digits = value.to_string();
        for at in (1..digits.len()).rev().skip(2).step_by(3) {
            digits.insert(at, separator);
        }
        Some(digits)
    }
}

/// A calendar without time zones. A copy shares the time.
#[derive(Clone, Default)]
pub struct FakeCalendar(pub Rc<Cell<Duration>>);

impl FakeCalendar {
    pub fn pass(&self, time: Duration) {
        self.0.set(self.0.get() + time);
    }
}

impl Calendar for FakeCalendar {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + self.0.get()
    }

    fn day(&self, at: SystemTime) -> String {
        let day = |time: Duration| time.as_secs() / 86_400;
        let at = day(at.duration_since(UNIX_EPOCH).unwrap_or_default());
        match day(self.0.get()).checked_sub(at) {
            Some(0) => "Today".to_owned(),
            Some(1) => "Yesterday".to_owned(),
            _ => format!("Day {at}"),
        }
    }

    fn time(&self, at: SystemTime, with_seconds: bool) -> String {
        let seconds = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let minutes = format!("{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60);
        if with_seconds {
            format!("{minutes}:{:02}", seconds % 60)
        } else {
            minutes
        }
    }
}

impl<S: Store> Store for &S {
    fn read(&self, record: Record) -> Result<Option<Vec<u8>>, PortError> {
        (**self).read(record)
    }

    fn replace(&self, record: Record, content: &[u8]) -> Result<(), PortError> {
        (**self).replace(record, content)
    }

    fn set_aside(&self, record: Record, why: Aside) -> Result<String, PortError> {
        (**self).set_aside(record, why)
    }

    fn stamp(&self, record: Record) -> Option<Stamp> {
        (**self).stamp(record)
    }

    fn exclusive(&self, work: &mut dyn FnMut() -> Result<(), PortError>) -> Result<(), PortError> {
        (**self).exclusive(work)
    }

    fn remove(&self, record: Record) -> Result<(), PortError> {
        (**self).remove(record)
    }

    fn remove_all(&self) -> Result<Vec<String>, PortError> {
        (**self).remove_all()
    }
}
