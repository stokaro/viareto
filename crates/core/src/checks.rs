//! The self-check: what has to be right on this computer, so that a link
//! reaches Viareto and opens where the user wants it.
//!
//! A check asks and changes nothing, and it starts no browser. Every port of
//! the core has a check here, or [`PORTS`] says why it has none.

use std::sync::Arc;

use serde::Serialize;

use crate::browsers::read_local;
use crate::feature::Platform;
use crate::managed::{self, Managed};
use crate::ports::{
    App, AtLogin, Availability, Catalog, Clipboard, Guesses, HeldKeys, Launcher, PageHosts,
    PickerPlace, PortError, Reach, Record, Registered, Registration, SourceApps, Startup, Store,
    Surroundings, TitleAccess, Trials,
};
use crate::request::{Confidence, Source};
use crate::role;
use crate::route::usable;
use crate::rules::review::{self, Local};
use crate::rules::{About, RuleProblem, Rules};
use crate::services::Service;
use crate::settings::{self, FileState, Settings};
use crate::sync;
use crate::target::{AppId, Browser, ProfilesUnknown, Workspaces};
use crate::trial::PATIENCE;

/// One link of the chain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Check {
    Settings,
    Registration,
    DefaultBrowser,
    Application,
    Login,
    Browsers,
    /// Only when the user has a file with browsers.
    BrowserFile,
    /// The folder with settings for several computers, if the user has one.
    Folder,
    /// What an organization has set, if it has.
    Managed,
    /// Only while the browser extension may ask about links on pages.
    Extension,
    Profiles,
    /// Only where the app of a service with workspaces is installed.
    Workspaces,
    Rules,
    SourceApp,
    HeldKeys,
    WindowTitles,
    Picker,
    OwnLinks,
    Clipboard,
    /// Outlook and Teams have a setting of their own for the browser. Only on
    /// Windows.
    OfficeLinks,
    /// Only when the user asks for it, because it opens a link.
    TestLink,
}

impl Check {
    /// The checks that change nothing, in the order of a link's way.
    pub const QUIET: [Check; 20] = [
        Check::Registration,
        Check::DefaultBrowser,
        Check::Application,
        Check::Login,
        Check::Settings,
        Check::Browsers,
        Check::BrowserFile,
        Check::Folder,
        Check::Managed,
        Check::Extension,
        Check::Profiles,
        Check::Workspaces,
        Check::Rules,
        Check::Picker,
        Check::SourceApp,
        Check::HeldKeys,
        Check::WindowTitles,
        Check::OwnLinks,
        Check::Clipboard,
        Check::OfficeLinks,
    ];

    /// The identity for programs. It never changes.
    pub const fn key(self) -> &'static str {
        match self {
            Check::Settings => "settings",
            Check::Registration => "registration",
            Check::DefaultBrowser => "default-browser",
            Check::Application => "application",
            Check::Login => "login",
            Check::Browsers => "browsers",
            Check::BrowserFile => "browser-file",
            Check::Folder => "folder",
            Check::Managed => "managed",
            Check::Extension => "extension",
            Check::Profiles => "profiles",
            Check::Workspaces => "workspaces",
            Check::Rules => "rules",
            Check::SourceApp => "source-app",
            Check::HeldKeys => "held-keys",
            Check::WindowTitles => "window-titles",
            Check::Picker => "picker",
            Check::OwnLinks => "own-links",
            Check::Clipboard => "clipboard",
            Check::OfficeLinks => "office-links",
            Check::TestLink => "test-link",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Check::Settings => "Settings file",
            Check::Registration => "Known to the system",
            Check::DefaultBrowser => "Default browser",
            Check::Application => "Running application",
            Check::Login => "Start at login",
            Check::Browsers => "Browsers",
            Check::BrowserFile => "Your file with browsers",
            Check::Folder => "Folder with the settings",
            Check::Managed => "Settings of your organization",
            Check::Extension => "The browser extension",
            Check::Profiles => "Browser profiles",
            Check::Workspaces => "Workspaces of Slack",
            Check::Rules => "Rules",
            Check::SourceApp => "App that a link comes from",
            Check::HeldKeys => "Held keys",
            Check::WindowTitles => "Titles of windows",
            Check::Picker => "Picker",
            Check::OwnLinks => "Browser extension and other programs",
            Check::Clipboard => "Copied links",
            Check::OfficeLinks => "Links in Outlook and Teams",
            Check::TestLink => "Test link",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Passed,
    Failed,
    /// The system has no such thing, or the user does not use it.
    NotApplicable,
    /// The system gave no answer.
    Unknown,
}

/// What puts a failed check right. The user does it, Viareto never does it on
/// its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fix {
    MakeDefault,
    StartAtLogin,
    /// The system's settings, where the user lets Viareto read the data of the
    /// browsers.
    OpenPermissions,
    /// The system asks the user whether Viareto may read the titles of
    /// windows.
    AllowTitles,
    /// Lets the system ask whether Viareto may use the menu of a browser.
    AllowMenus,
    /// The page of the settings with the browsers.
    ChooseBrowser,
    /// The page of the settings with the rules.
    ShowRules,
    /// The options for what the user copies.
    ClipboardOptions,
}

impl Fix {
    pub const fn key(self) -> &'static str {
        match self {
            Fix::MakeDefault => "make-default",
            Fix::StartAtLogin => "start-at-login",
            Fix::OpenPermissions => "open-permissions",
            Fix::AllowTitles => "allow-titles",
            Fix::AllowMenus => "allow-menus",
            Fix::ChooseBrowser => "choose-browser",
            Fix::ShowRules => "show-rules",
            Fix::ClipboardOptions => "clipboard-options",
        }
    }

    /// The same for somebody in a terminal.
    pub const fn advice(self, platform: Platform) -> &'static str {
        match (self, platform) {
            (Fix::MakeDefault, Platform::Macos) => {
                "Open Viareto and choose “Make Default…” in its settings."
            }
            (Fix::MakeDefault, _) => "Run: viareto-cli default-browser set",
            (Fix::StartAtLogin, _) => {
                "Open Viareto and switch on “Start at login” in its settings."
            }
            (Fix::OpenPermissions, _) => {
                "Allow it in System Settings, under Privacy & Security and Full Disk Access, and \
                 start Viareto again."
            }
            (Fix::AllowMenus, _) => {
                "Open Viareto and choose “Allow…” on the page Browsers of its settings."
            }
            (Fix::AllowTitles, _) => {
                "Allow it in System Settings, under Privacy & Security, on the page that the \
                 message names."
            }
            (Fix::ChooseBrowser, _) => "Open Viareto and choose another browser in its settings.",
            (Fix::ShowRules, _) => "Run: viareto-cli rules check",
            (Fix::ClipboardOptions, _) => {
                "Open Viareto and switch off the options for copied links in its settings."
            }
        }
    }

    /// The command that does it, where there is one.
    pub fn command(self, platform: Platform) -> Option<&'static str> {
        match self {
            Fix::MakeDefault if platform != Platform::Macos => {
                Some("viareto-cli default-browser set")
            }
            Fix::ShowRules => Some("viareto-cli rules check"),
            _ => None,
        }
    }
}

/// What one check found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    pub check: Check,
    pub verdict: Verdict,
    /// One or two sentences for a person who knows nothing about any of this.
    pub text: String,
    pub fix: Option<Fix>,
}

impl Finding {
    pub fn new(check: Check, verdict: Verdict, text: impl Into<String>) -> Finding {
        Finding {
            check,
            verdict,
            text: text.into(),
            fix: None,
        }
    }

    fn fix(self, fix: Fix) -> Finding {
        Finding {
            fix: Some(fix),
            ..self
        }
    }
}

/// What the checks ask.
#[derive(Clone, Copy)]
pub struct Patient<'a> {
    pub settings: &'a Settings,
    pub store: &'a dyn Store,
    pub catalog: &'a dyn Catalog,
    pub registration: &'a dyn Registration,
    pub startup: &'a dyn Startup,
    pub sources: &'a dyn SourceApps,
    pub keys: &'a dyn HeldKeys,
    /// `None` when only the application itself can say it.
    pub titles: Option<TitleAccess>,
    pub clipboard: &'a dyn Clipboard,
    pub surroundings: &'a dyn Surroundings,
    pub page_hosts: &'a dyn PageHosts,
    pub platform: Platform,
}

/// Why a port has no check of its own.
pub enum Covered {
    By(&'static [Check]),
    Not(&'static str),
}

/// Every port of the core. A test compares the names with the source, so that
/// a new port gets a check or a reason.
pub const PORTS: &[(&str, Covered)] = &[
    (
        "Catalog",
        Covered::By(&[
            Check::Browsers,
            Check::Profiles,
            Check::Workspaces,
            Check::Rules,
            Check::OfficeLinks,
        ]),
    ),
    (
        "Launcher",
        Covered::Not(
            "a check starts no browser; the list of the browsers has only those that are there",
        ),
    ),
    (
        "Automations",
        Covered::Not("they are programs of the user, and a check runs none"),
    ),
    (
        "Registration",
        Covered::By(&[Check::Registration, Check::DefaultBrowser, Check::OwnLinks]),
    ),
    ("Startup", Covered::By(&[Check::Login])),
    ("SourceApps", Covered::By(&[Check::SourceApp])),
    ("HeldKeys", Covered::By(&[Check::HeldKeys])),
    ("WindowTitles", Covered::By(&[Check::WindowTitles])),
    (
        "Session",
        Covered::Not("a locked screen or a browser that does not run is no fault"),
    ),
    ("Clipboard", Covered::By(&[Check::Clipboard])),
    ("Copies", Covered::By(&[Check::Clipboard])),
    (
        "DesktopKeys",
        Covered::Not("the page with the shortcuts shows what the desktop has given"),
    ),
    (
        "Files",
        Covered::Not("only files that the user names are read, and an error appears there"),
    ),
    (
        "Network",
        Covered::Not("a check would send a request, and a link that is not expanded still opens"),
    ),
    (
        "ScriptEngine",
        Covered::Not("it is a part of the program, and the editor tries a script"),
    ),
    ("Clock", Covered::Not("it cannot fail")),
    ("Calendar", Covered::Not("it cannot fail")),
    ("Zone", Covered::Not("it cannot fail")),
    (
        "Store",
        Covered::By(&[Check::Settings, Check::BrowserFile, Check::Managed]),
    ),
    ("Folders", Covered::By(&[Check::Folder])),
    (
        "Surroundings",
        Covered::By(&[Check::Application, Check::Picker]),
    ),
    ("Trials", Covered::By(&[Check::TestLink])),
    ("PageHosts", Covered::By(&[Check::Extension])),
];

/// Does every check that changes nothing.
pub fn examine(patient: Patient<'_>) -> Vec<Finding> {
    let browsers = patient.catalog.browsers();
    let own_browsers = patient.store.read(Record::Browsers);
    let shared = sync::local(patient.store).ok().flatten();
    let managed = managed::read(patient.store);
    let slack = Service::find("slack").and_then(|slack| {
        slack
            .apps(patient.platform, patient.catalog)
            .into_iter()
            .next()
    });
    Check::QUIET
        .into_iter()
        .filter(|check| *check != Check::OfficeLinks || patient.platform == Platform::Windows)
        .filter(|check| *check != Check::Workspaces || slack.is_some())
        .filter(|check| *check != Check::BrowserFile || !matches!(own_browsers, Ok(None)))
        .filter(|check| *check != Check::Folder || shared.is_some())
        .filter(|check| *check != Check::Managed || !matches!(managed, Ok(None)))
        .filter(|check| *check != Check::Extension || patient.settings.links.extension)
        .map(|check| match check {
            Check::Settings => settings_file(patient.store),
            Check::Registration => registration(patient),
            Check::DefaultBrowser => default_browser(patient),
            Check::Application => application(patient.surroundings),
            Check::Login => login(patient),
            Check::Browsers => found_browsers(patient, &browsers),
            Check::BrowserFile => browser_file(&own_browsers),
            Check::Folder => folder(shared.as_ref()),
            Check::Managed => organization(&managed),
            Check::Extension => extension(&browsers, patient.page_hosts),
            Check::Profiles => profiles(&browsers, patient.platform),
            Check::Workspaces => workspaces(slack.as_ref(), patient.platform),
            Check::Rules => rules(patient, &browsers),
            Check::SourceApp => source_app(patient),
            Check::HeldKeys => held_keys(patient.keys),
            Check::WindowTitles => window_titles(patient),
            Check::Picker => picker(patient.surroundings),
            Check::OwnLinks => own_links(patient),
            Check::OfficeLinks => office_links(patient.catalog),
            Check::Clipboard | Check::TestLink => clipboard(patient),
        })
        .collect()
}

fn settings_file(store: &dyn Store) -> Finding {
    let finding = |verdict, text: &str| Finding::new(Check::Settings, verdict, text);
    let state = match settings::load(store) {
        Ok((loaded, _)) => loaded.state,
        Err(error) => {
            return finding(
                Verdict::Failed,
                &format!("The settings cannot be read, so your rules do not work: {error}."),
            );
        }
    };
    match state {
        FileState::Missing => finding(
            Verdict::Passed,
            "You have not changed any setting yet. The usual ones apply.",
        ),
        FileState::Current | FileState::Migrated { .. } => {
            finding(Verdict::Passed, "Your settings and rules can be read.")
        }
        FileState::Newer { .. } => finding(
            Verdict::Failed,
            "A newer version of Viareto wrote the settings. This one uses what it understands and \
             changes nothing. Update Viareto.",
        ),
        FileState::Damaged { problems } => finding(
            Verdict::Failed,
            &format!(
                "A part of the settings cannot be read and uses its defaults: {}.",
                problems.join("; ")
            ),
        ),
    }
}

fn registration(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Registration, verdict, text);
    match patient.registration.registered() {
        Ok(Availability::Available(Registered::Yes)) => finding(
            Verdict::Passed,
            "The system knows that Viareto opens links.".to_owned(),
        ),
        Ok(Availability::Available(Registered::Broken(why))) => finding(
            Verdict::Failed,
            format!("The system knows Viareto, but a link may not start it: {why}."),
        )
        .fix(Fix::MakeDefault),
        Ok(Availability::Available(Registered::No)) => {
            let text = "The system does not know that Viareto opens links.";
            not_known(patient.platform, finding(Verdict::Failed, text.to_owned()))
        }
        Ok(Availability::Unavailable(why)) => finding(Verdict::Unknown, no_answer(&why)),
        Err(error) => finding(Verdict::Unknown, no_answer(&error)),
    }
}

/// How the system gets to know Viareto. macOS reads it from the application.
fn not_known(platform: Platform, finding: Finding) -> Finding {
    match platform {
        Platform::Macos => Finding {
            text: format!(
                "{} Put Viareto into the Applications folder and open it there.",
                finding.text
            ),
            ..finding
        },
        Platform::Windows | Platform::Linux => finding.fix(Fix::MakeDefault),
    }
}

fn no_answer(why: &dyn std::fmt::Display) -> String {
    format!("The system gave no answer: {why}.")
}

fn default_browser(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::DefaultBrowser, verdict, text);
    match patient.registration.status() {
        Ok(Availability::Available(status)) => match role::others(&status, patient.catalog) {
            None => finding(
                Verdict::Passed,
                "The links that you click in other apps come to Viareto.".to_owned(),
            ),
            Some(text) => finding(Verdict::Failed, text).fix(Fix::MakeDefault),
        },
        Ok(Availability::Unavailable(why)) => finding(Verdict::Unknown, no_answer(&why)),
        Err(error) => finding(Verdict::Unknown, no_answer(&error)),
    }
}

fn application(surroundings: &dyn Surroundings) -> Finding {
    let (verdict, text) = match surroundings.resident() {
        Reach::Answers => (Verdict::Passed, "Viareto runs and takes links.".to_owned()),
        Reach::NotRunning => (
            Verdict::Passed,
            "Viareto does not run now. The next link starts it.".to_owned(),
        ),
        Reach::Silent(why) => (
            Verdict::Failed,
            format!(
                "Viareto runs, but it does not take links: {why}. They open without it, and it \
                 cannot ask you. Quit Viareto and start it again."
            ),
        ),
    };
    Finding::new(Check::Application, verdict, text)
}

fn login(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Login, verdict, text);
    match patient.startup.at_login() {
        Ok(Availability::Available(AtLogin::On)) => finding(
            Verdict::Passed,
            "Viareto starts when you log in, so the first link opens without a delay.".to_owned(),
        ),
        Ok(Availability::Available(AtLogin::Off)) => finding(
            Verdict::NotApplicable,
            "This is switched off. The first link after a login takes a moment longer.".to_owned(),
        )
        .fix(Fix::StartAtLogin),
        Ok(Availability::Available(AtLogin::Refused)) => finding(
            Verdict::Failed,
            match patient.platform {
                Platform::Macos => {
                    "macOS does not start Viareto. It is switched off in System Settings, under \
                     General, Login Items."
                }
                Platform::Windows => {
                    "Windows does not start Viareto. It is switched off in Settings, under Apps, \
                     Startup."
                }
                Platform::Linux => {
                    "The desktop does not start Viareto. It is switched off in the settings of the \
                     desktop."
                }
            }
            .to_owned(),
        )
        .fix(Fix::StartAtLogin),
        Ok(Availability::Unavailable(why)) => finding(
            Verdict::NotApplicable,
            format!("Viareto cannot start at login here: {why}."),
        ),
        Err(error) => finding(Verdict::Unknown, no_answer(&error)),
    }
}

fn found_browsers(patient: Patient<'_>, browsers: &Result<Vec<Browser>, PortError>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Browsers, verdict, text);
    let browsers = match browsers {
        Ok(browsers) => browsers,
        Err(error) => {
            return finding(
                Verdict::Failed,
                format!("The browsers cannot be listed: {error}."),
            );
        }
    };
    // Other apps that take links, such as a terminal, are in the list too.
    let names: Vec<&str> = browsers
        .iter()
        .filter(|browser| browser.is_browser)
        .map(|browser| browser.name.as_str())
        .collect();
    if names.is_empty() {
        return finding(
            Verdict::Failed,
            "No browser was found on this computer, so no link can open.".to_owned(),
        );
    }
    let settings = patient.settings;
    let mut roles = vec![
        ("primary".to_owned(), settings.primary.as_ref()),
        ("alternative".to_owned(), Some(&settings.alternative)),
    ];
    for mode in &settings.modes {
        let name = &mode.name;
        roles.push((format!("primary ({name})"), mode.primary.as_ref()));
        roles.push((format!("alternative ({name})"), mode.alternative.as_ref()));
    }
    let mut gone = Vec::new();
    let mut notices = Vec::new();
    for (role, target) in roles {
        let find = |target| usable(target, browsers, |id| patient.catalog.app(id));
        match target.map(find) {
            Some(Ok(notice)) => notices.extend(notice),
            Some(Err(_)) => gone.push(role),
            None => {}
        }
    }
    if !gone.is_empty() {
        let (noun, verb) = if gone.len() == 1 {
            ("browser", "is")
        } else {
            ("browsers", "are")
        };
        return finding(
            Verdict::Failed,
            format!(
                "Your {} {noun} {verb} not on this computer any more. The links open in another \
                 one.",
                gone.join(" and ")
            ),
        )
        .fix(Fix::ChooseBrowser);
    }
    // A profile that is gone.
    if !notices.is_empty() {
        return finding(Verdict::Failed, notices.join(" ")).fix(Fix::ChooseBrowser);
    }
    finding(Verdict::Passed, format!("Found: {}.", names.join(", ")))
}

/// The rules that never match, and those whose links open elsewhere. The other
/// findings about rules are no faults.
fn rules(patient: Patient<'_>, browsers: &Result<Vec<Browser>, PortError>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Rules, verdict, text);
    let rules = &patient.settings.rules;
    let no_keys = match patient.keys.held() {
        Availability::Available(_) => None,
        Availability::Unavailable(why) => Some(why),
    };
    let local = Local {
        taken: patient.settings.held_key(patient.platform),
        no_keys: no_keys.as_deref(),
        no_titles: match patient.titles {
            Some(TitleAccess::Never(why)) => Some(why),
            _ => None,
        },
        modes: &patient.settings.modes,
        cleans: patient.settings.links.clean,
    };
    let count = rules.iter().filter(|rule| rule.enabled).count();
    if count == 0 {
        let text = "No rule is switched on.".to_owned();
        return finding(Verdict::NotApplicable, text);
    }
    let findings = match browsers {
        Ok(browsers) => {
            let app = |id: &AppId| patient.catalog.app(id);
            review::review(rules, local, review::destinations(browsers, app))
        }
        Err(_) => review::review(rules, local, |_| None),
    };
    let named = |is_meant: fn(&review::Check) -> bool| -> Vec<String> {
        let findings = findings.iter().filter(|finding| is_meant(&finding.check));
        findings
            .filter_map(|finding| rules.iter().find(|rule| rule.id == finding.rule))
            .map(|rule| format!("“{}”", rule.name))
            .collect()
    };
    let some = |names: &[String]| match names.len() {
        0..=4 => names.join(", "),
        count => format!("{} and {} more", names[..3].join(", "), count - 3),
    };
    let absent = named(|check| {
        let review::Check::CannotMatch(why) = check else {
            return false;
        };
        *why == review::Never::Problem(RuleProblem::NoTarget)
    });
    let dead = named(|check| {
        let review::Check::CannotMatch(why) = check else {
            return false;
        };
        *why != review::Never::Problem(RuleProblem::NoTarget)
    });
    let gone = named(|check| matches!(check, review::Check::NoDestination(_)));
    let mut texts = Vec::new();
    match gone.len() {
        0 => {}
        1 => texts.push(format!(
            "The links of one rule open elsewhere, because its destination cannot be used: {}.",
            some(&gone)
        )),
        count => texts.push(format!(
            "The links of {count} rules open elsewhere, because their destinations cannot be \
             used: {}.",
            some(&gone)
        )),
    }
    match absent.len() {
        0 => {}
        1 => texts.push(format!(
            "One rule from another system has no destination on this one yet, so it is passed \
             over: {}.",
            some(&absent)
        )),
        count => texts.push(format!(
            "{count} rules from another system have no destination on this one yet, so they are \
             passed over: {}.",
            some(&absent)
        )),
    }
    match dead.len() {
        0 => {}
        1 => texts.push(format!("No link can match one rule: {}.", some(&dead))),
        count => texts.push(format!("No link can match {count} rules: {}.", some(&dead))),
    }
    if !texts.is_empty() {
        return finding(Verdict::Failed, texts.join(" ")).fix(Fix::ShowRules);
    }
    if browsers.is_err() {
        return finding(
            Verdict::Unknown,
            "The browsers cannot be listed, so nobody knows whether the rules can open their \
             links."
                .to_owned(),
        );
    }
    let text = match count {
        1 => "Your rule can match, and its destination is there.".to_owned(),
        _ => format!("Your {count} rules can match, and their destinations are there."),
    };
    finding(Verdict::Passed, text)
}

fn extension(browsers: &Result<Vec<Browser>, PortError>, hosts: &dyn PageHosts) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Extension, verdict, text);
    let Ok(browsers) = browsers else {
        let text = "Nobody knows the browsers, so nobody knows whether they can ask.";
        return finding(Verdict::Unknown, text.to_owned());
    };
    let (can, cannot): (Vec<_>, Vec<_>) = hosts
        .look(browsers)
        .into_iter()
        .partition(|(_, result)| result.is_ok());
    let can: Vec<String> = can.into_iter().map(|(name, _)| name).collect();
    let cannot: Vec<String> = cannot
        .into_iter()
        .filter_map(|(name, result)| Some(format!("{name} cannot ask: {}.", result.err()?)))
        .collect();
    let mut text = match can.as_slice() {
        [] => "The extension can ask Viareto in no browser.".to_owned(),
        can => format!("The extension can ask Viareto in {}.", can.join(", ")),
    };
    for line in &cannot {
        text.push(' ');
        text.push_str(line);
    }
    let verdict = if can.is_empty() {
        Verdict::Failed
    } else {
        Verdict::Passed
    };
    finding(verdict, text)
}

/// Whether what the organization has set can be read, and what this version
/// does not know of it.
fn organization(managed: &Result<Option<Arc<Managed>>, String>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Managed, verdict, text);
    let managed = match managed {
        Ok(Some(managed)) => managed,
        Ok(None) => {
            let text = "No organization manages Viareto here.".to_owned();
            return finding(Verdict::NotApplicable, text);
        }
        Err(why) => {
            return finding(
                Verdict::Failed,
                format!(
                    "What your organization has set has a mistake, so nothing of it counts: \
                     {why}. Tell it to whoever manages this computer."
                ),
            );
        }
    };
    let count = |count: usize, one: &str, many: &str| match count {
        1 => format!("one {one}"),
        count => format!("{count} {many}"),
    };
    let text = format!(
        "Managed by {}: {} and {} that you cannot change.",
        managed.organization(),
        count(managed.rules().len(), "rule", "rules"),
        count(managed.locked(), "setting", "settings"),
    );
    if managed.unknown.is_empty() {
        return finding(Verdict::Passed, text);
    }
    finding(
        Verdict::Failed,
        format!(
            "{text} This version of Viareto does not know the following: {}.",
            managed.unknown.join("; ")
        ),
    )
}

/// What the last look at the folder has found.
fn folder(shared: Option<&sync::Local>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Folder, verdict, text);
    let Some(shared) = shared else {
        let text = "Your settings are on this computer only.".to_owned();
        return finding(Verdict::NotApplicable, text);
    };
    let place = shared.folder.path.display();
    match &shared.folder.trouble {
        Some(why) => finding(
            Verdict::Failed,
            format!(
                "Viareto uses the settings that it knows, because those in {place} cannot be \
                 used: {why}. Your changes wait on this computer."
            ),
        ),
        None => finding(
            Verdict::Passed,
            format!("Your settings are in {place}, for all your computers."),
        ),
    }
}

fn browser_file(content: &Result<Option<Vec<u8>>, PortError>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::BrowserFile, verdict, text);
    let failed = |why: &str| {
        let text = format!(
            "Your file {} has a mistake, so nothing in it counts: {why}.",
            Record::Browsers.file_name()
        );
        finding(Verdict::Failed, text)
    };
    let content = match content {
        Ok(content) => content.as_deref().unwrap_or_default(),
        Err(error) => return failed(&error.to_string()),
    };
    let local = match read_local(content) {
        Ok((_, local)) => local,
        Err(why) => return failed(&why),
    };
    let say = |what: &str, keys: &[String]| match keys {
        [] => None,
        keys => Some(format!("{what} {}", keys.join(", "))),
    };
    let parts = [
        say("adds", &local.added),
        say("replaces what Viareto knows about", &local.replaced),
    ];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    let text = match &parts[..] {
        [] => "Your file with browsers is empty.".to_owned(),
        parts => format!(
            "Your file {} {}.",
            Record::Browsers.file_name(),
            parts.join(" and ")
        ),
    };
    finding(Verdict::Passed, text)
}

fn profiles(browsers: &Result<Vec<Browser>, PortError>, platform: Platform) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Profiles, verdict, text);
    let Ok(browsers) = browsers else {
        return finding(
            Verdict::Unknown,
            "The browsers cannot be listed, so nobody knows their profiles.".to_owned(),
        );
    };
    let names = |why: Option<ProfilesUnknown>| -> Vec<&str> {
        let browsers = browsers.iter().filter(|browser| browser.is_browser);
        browsers
            .filter(|browser| browser.capabilities.profiles && browser.profiles_unknown == why)
            .map(|browser| browser.name.as_str())
            .collect()
    };
    let refused = names(Some(ProfilesUnknown::NotPermitted));
    if !refused.is_empty() {
        let refused = finding(
            Verdict::Failed,
            format!(
                "The system does not let Viareto read which profiles these browsers have: {}. \
                 Links still open there, but you cannot choose the profile.",
                refused.join(", ")
            ),
        );
        return if platform == Platform::Macos {
            refused.fix(Fix::OpenPermissions)
        } else {
            refused
        };
    }
    let unreadable = names(Some(ProfilesUnknown::Unreadable));
    if !unreadable.is_empty() {
        return finding(
            Verdict::Failed,
            format!(
                "The list of profiles of these browsers cannot be read: {}. Links still open \
                 there, but you cannot choose the profile.",
                unreadable.join(", ")
            ),
        );
    }
    let menus = names(Some(ProfilesUnknown::MenuNotPermitted));
    if !menus.is_empty() {
        return finding(
            Verdict::Failed,
            format!(
                "The system does not let Viareto use the menu of {}. Links still open there, but \
                 not in a profile or a private window that you choose.",
                menus.join(", ")
            ),
        )
        .fix(Fix::AllowMenus);
    }
    let unseen = names(Some(ProfilesUnknown::MenuNotSeen));
    if !unseen.is_empty() {
        return finding(
            Verdict::Unknown,
            format!(
                "Viareto reads the profiles of {} from its menu. Open it once.",
                unseen.join(", ")
            ),
        );
    }
    if names(None).is_empty() {
        return finding(
            Verdict::NotApplicable,
            "No browser here has profiles that Viareto can use.".to_owned(),
        );
    }
    finding(
        Verdict::Passed,
        "Viareto can read which profiles your browsers have.".to_owned(),
    )
}

fn workspaces(slack: Option<&App>, platform: Platform) -> Finding {
    let finding = |verdict, text: &str| Finding::new(Check::Workspaces, verdict, text);
    match slack.map(|slack| &slack.workspaces) {
        Some(Workspaces::Known(all)) if !all.is_empty() => finding(
            Verdict::Passed,
            &match all.len() {
                1 => "Slack is signed in to one workspace, and its links open in the app.".into(),
                count => format!(
                    "Slack is signed in to {count} workspaces, and their links open in the app."
                ),
            },
        ),
        Some(Workspaces::Unknown(ProfilesUnknown::NotPermitted)) => {
            let refused = finding(
                Verdict::Failed,
                "The system does not let Viareto read to which workspaces Slack is signed in. \
                 Their links open in the browser.",
            );
            if platform == Platform::Macos {
                refused.fix(Fix::OpenPermissions)
            } else {
                refused
            }
        }
        Some(Workspaces::Unknown(ProfilesUnknown::Unreadable)) => finding(
            Verdict::Failed,
            "Viareto cannot read to which workspaces Slack is signed in. This version of Slack may \
             keep the list in another way. The links open in the browser.",
        ),
        _ => finding(
            Verdict::NotApplicable,
            "Slack is not signed in to a workspace, so its links open in the browser.",
        ),
    }
}

fn source_app(patient: Patient<'_>) -> Finding {
    let text = match patient.sources.guesses() {
        Guesses::Sometimes => {
            "Viareto sees from which app a link comes, so a rule can use it. Where the system does \
             not say it, Viareto takes the app in front."
        }
        Guesses::Mostly => {
            "This desktop hides from which app most links come. Viareto takes the app in front, so \
             a rule for an app can be wrong when a program opens a link in the background."
        }
        Guesses::Never => {
            "Viareto sees which app has started it for a link. For some apps this desktop does not \
             tell it, and then no rule for an app applies."
        }
    };
    Finding::new(Check::SourceApp, Verdict::Passed, text)
}

fn held_keys(keys: &dyn HeldKeys) -> Finding {
    match keys.held() {
        Availability::Available(_) => Finding::new(
            Check::HeldKeys,
            Verdict::Passed,
            "Viareto sees which keys you hold during a click, so the key for the alternative \
             browser works.",
        ),
        Availability::Unavailable(why) => Finding::new(
            Check::HeldKeys,
            Verdict::NotApplicable,
            format!("The key for the alternative browser does not work here, because {why}."),
        ),
    }
}

fn window_titles(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::WindowTitles, verdict, text);
    if !Rules::compile(&patient.settings.rules).look_at(About::Title) {
        let text = "No rule looks at the title of a window, so Viareto reads none.";
        return finding(Verdict::NotApplicable, text.to_owned());
    }
    match patient.titles {
        Some(TitleAccess::Open) => {
            let text = "Viareto can read the title of the window that a link comes from.";
            finding(Verdict::Passed, text.to_owned())
        }
        Some(TitleAccess::Asks(name)) => finding(
            Verdict::Failed,
            format!(
                "A rule looks at the title of a window, and the system does not let Viareto read \
                 it. The permission has the name “{name}”."
            ),
        )
        .fix(Fix::AllowTitles),
        // The check of the rules names the rule.
        Some(TitleAccess::Never(why)) => finding(
            Verdict::NotApplicable,
            format!("No rule can look at the title of a window here, because {why}."),
        ),
        None => finding(
            Verdict::Unknown,
            "A rule looks at the title of a window. The page Diagnostics in the settings says \
             whether Viareto can read it."
                .to_owned(),
        ),
    }
}

fn picker(surroundings: &dyn Surroundings) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Picker, verdict, text);
    match surroundings.picker() {
        Availability::Available(PickerPlace::AtPointer) => finding(
            Verdict::Passed,
            "The picker appears above every window, at the pointer.".to_owned(),
        ),
        Availability::Available(PickerPlace::ByDesktop) => finding(
            Verdict::Passed,
            "The picker is a window like any other here: the desktop chooses its place and gives \
             it the keyboard."
                .to_owned(),
        ),
        Availability::Unavailable(why) => finding(
            Verdict::NotApplicable,
            format!("No picker can appear here, because {why}. Links open without a question."),
        ),
    }
}

fn own_links(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::OwnLinks, verdict, text);
    match patient.registration.takes_own_links() {
        Ok(Availability::Available(true)) => finding(
            Verdict::Passed,
            "What the browser extension and other programs send comes to Viareto.".to_owned(),
        ),
        Ok(Availability::Available(false)) => {
            let text = "What the browser extension and other programs send does not come to \
                        Viareto, because the system does not know the links that begin with \
                        “viareto:”.";
            not_known(patient.platform, finding(Verdict::Failed, text.to_owned()))
        }
        Ok(Availability::Unavailable(why)) => finding(Verdict::Unknown, no_answer(&why)),
        Err(error) => finding(Verdict::Unknown, no_answer(&error)),
    }
}

fn clipboard(patient: Patient<'_>) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::Clipboard, verdict, text);
    if !patient.settings.clipboard.is_used() {
        return finding(
            Verdict::NotApplicable,
            "Viareto does not look at what you copy. The options for that are switched off."
                .to_owned(),
        );
    }
    match patient.clipboard.shows_copies() {
        Availability::Available(()) => finding(
            Verdict::Passed,
            "Viareto sees what you copy, as you have switched it on.".to_owned(),
        ),
        Availability::Unavailable(why) => finding(
            Verdict::Failed,
            format!("Copied links stay as they are, because {why}."),
        )
        .fix(Fix::ClipboardOptions),
    }
}

/// The apps from Microsoft that open links in Edge until the user chooses
/// another browser in their own settings, and the place of that choice.
/// <https://support.microsoft.com/outlook/web-links-from-outlook-emails-and-teams-chats-open-in-microsoft-edge>
const OFFICE: &[(&str, &str)] = &[
    (
        "Microsoft.Office.OUTLOOK.EXE.15",
        "In Outlook it is under File, Options, Advanced, File and browser preferences.",
    ),
    (
        "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows",
        "In the new Outlook it is in the settings, under General, Files and links.",
    ),
    (
        "MSTeams_8wekyb3d8bbwe!MSTeams",
        "In Teams it is in the settings, under Files and links.",
    ),
];

/// No app can read that choice, so this only says where it is.
fn office_links(catalog: &dyn Catalog) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::OfficeLinks, verdict, text);
    let found = OFFICE
        .iter()
        .filter(|(id, _)| catalog.has_app(&AppId::new(*id)));
    let places: Vec<&str> = found.map(|(_, place)| *place).collect();
    if places.is_empty() {
        return finding(
            Verdict::NotApplicable,
            "Neither Outlook nor Teams is installed.".to_owned(),
        );
    }
    let shared = if places.len() > 1 {
        " A choice in one of them counts for all."
    } else {
        ""
    };
    finding(
        Verdict::Unknown,
        format!(
            "These apps have a setting of their own for the browser, and open links in Microsoft \
             Edge until you change it. {}{shared}",
            places.join(" ")
        ),
    )
}

/// Opens a link the way every other app does, and waits until it arrives. No
/// browser opens: Viareto knows the link again.
pub fn send_test_link(
    patient: Patient<'_>,
    launcher: &dyn Launcher,
    trials: &dyn Trials,
) -> Finding {
    let finding = |verdict, text: String| Finding::new(Check::TestLink, verdict, text);
    // Another browser would show an error page.
    if let Ok(Availability::Available(status)) = patient.registration.status()
        && !status.has_https()
    {
        let why = role::others(&status, patient.catalog).unwrap_or_default();
        return finding(Verdict::Failed, format!("The link was not sent. {why}"))
            .fix(Fix::MakeDefault);
    }
    let trial = match trials.begin() {
        Ok(trial) => trial,
        Err(error) => {
            return finding(Verdict::Unknown, format!("The link was not sent: {error}."));
        }
    };
    if let Err(error) = launcher.open_with_handler(&trial.link()) {
        trials.end(&trial);
        return finding(
            Verdict::Failed,
            format!("The system did not open the link: {error}."),
        );
    }
    // One that comes later still belongs to a test, and no browser should open
    // it. So the test ends only with an answer.
    let Some(receipt) = trials.wait(&trial, PATIENCE) else {
        return finding(
            Verdict::Failed,
            format!(
                "The link was sent, but it did not come to Viareto within {} seconds.",
                PATIENCE.as_secs()
            ),
        );
    };
    trials.end(&trial);
    let from = match &receipt.source {
        Source::Known(app) if app.confidence == Confidence::Certain => {
            format!("The system said that it came from {}.", app.name)
        }
        Source::Known(app) => format!("Viareto took {} for the app that it came from.", app.name),
        Source::Unknown(_) => "The system did not say from which app it came.".to_owned(),
    };
    finding(
        Verdict::Passed,
        format!("The link came to Viareto, as every link does. {from}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::DefaultBrowser;
    use crate::ports::fake::{FakeStore, FakeSystem, app, browser, slack};
    use crate::request::SourceApp;
    use crate::rules::{Matcher, MatcherKind, Rule};
    use crate::target::{Family, Target};

    struct Bench {
        system: FakeSystem,
        store: FakeStore,
        settings: Settings,
        platform: Platform,
    }

    impl Bench {
        /// Everything is right.
        fn new() -> Bench {
            let system = FakeSystem::with_browsers();
            *system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
                http: Some("viareto".into()),
                https: Some("viareto".into()),
            });
            *system.at_login.borrow_mut() = Availability::Available(AtLogin::On);
            Bench {
                system,
                store: FakeStore::default(),
                settings: Settings::default(),
                platform: Platform::Windows,
            }
        }

        fn patient(&self) -> Patient<'_> {
            Patient {
                settings: &self.settings,
                store: &self.store,
                catalog: &self.system,
                registration: &self.system,
                startup: &self.system,
                sources: &self.system,
                keys: &self.system,
                titles: Some(self.system.titles.get()),
                clipboard: &self.system,
                surroundings: &self.system,
                page_hosts: &self.system,
                platform: self.platform,
            }
        }

        fn find(&self, check: Check) -> Finding {
            let mut found = examine(self.patient()).into_iter();
            found.find(|finding| finding.check == check).unwrap()
        }

        fn verdict(&self, check: Check) -> (Verdict, Option<Fix>) {
            let finding = self.find(check);
            (finding.verdict, finding.fix)
        }

        fn test_link(&self) -> Finding {
            send_test_link(self.patient(), &self.system, &self.system)
        }
    }

    fn no<T>() -> Availability<T> {
        Availability::unavailable("nobody knows")
    }

    #[test]
    fn a_computer_without_faults_passes() {
        let findings = examine(Bench::new().patient());
        // There is no Slack here, no file with browsers, no folder and no
        // organization, and the extension does not ask.
        assert_eq!(findings.len(), Check::QUIET.len() - 5);
        for finding in findings {
            let expected = match finding.check {
                // The options are off, unless the user wants them, and there
                // are no rules.
                Check::Clipboard | Check::OfficeLinks | Check::Rules | Check::WindowTitles => {
                    Verdict::NotApplicable
                }
                _ => Verdict::Passed,
            };
            assert_eq!(finding.verdict, expected, "{finding:?}");
            assert_eq!(finding.fix, None, "{finding:?}");
        }
    }

    #[test]
    fn a_check_starts_nothing_and_changes_nothing() {
        let bench = Bench::new();
        examine(bench.patient());
        assert!(bench.system.launched.borrow().is_empty());
        assert!(bench.system.handed_over.borrow().is_empty());
        assert!(bench.system.asked.borrow().is_empty());
        assert!(bench.system.trials.borrow().is_empty());
    }

    #[test]
    fn every_port_has_a_check_or_a_reason() {
        let source = include_str!("ports.rs");
        let mut ports: Vec<&str> = source
            .lines()
            .filter_map(|line| line.strip_prefix("pub trait "))
            .filter_map(|line| line.split([' ', ':']).next())
            .collect();
        let mut listed: Vec<&str> = PORTS.iter().map(|(port, _)| *port).collect();
        ports.sort_unstable();
        listed.sort_unstable();
        assert_eq!(ports, listed);
        let mut covered = Vec::new();
        for (port, by) in PORTS {
            match by {
                Covered::By(checks) => covered.extend(checks.iter().copied()),
                Covered::Not(why) => assert!(why.len() > 10, "{port}"),
            }
        }
        for check in Check::QUIET.into_iter().chain([Check::TestLink]) {
            assert!(covered.contains(&check), "{check:?}");
        }
    }

    #[test]
    fn the_keys_are_different() {
        let mut keys: Vec<&str> = Check::QUIET.map(Check::key).to_vec();
        keys.push(Check::TestLink.key());
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }

    #[test]
    fn the_default_browser_is_named() {
        let bench = Bench::new();
        for app in ["firefox", "gone"] {
            *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
                http: Some("viareto".into()),
                https: Some(app.into()),
            });
            assert_eq!(
                bench.verdict(Check::DefaultBrowser),
                (Verdict::Failed, Some(Fix::MakeDefault))
            );
        }
        *bench.system.default_browser.borrow_mut() = no();
        let finding = bench.find(Check::DefaultBrowser);
        assert_eq!(finding.verdict, Verdict::Unknown);
        assert_eq!(finding.text, "The system gave no answer: nobody knows.");
    }

    #[test]
    fn outlook_and_teams_have_a_setting_of_their_own() {
        let mut bench = Bench::new();
        let check = Check::OfficeLinks;
        assert_eq!(bench.verdict(check), (Verdict::NotApplicable, None));
        let install = |id: &str| bench.system.apps.borrow_mut().push(app(id, id));
        install("MSTeams_8wekyb3d8bbwe!MSTeams");
        let finding = bench.find(check);
        assert_eq!(finding.verdict, Verdict::Unknown);
        assert!(finding.text.ends_with("under Files and links."));
        install("Microsoft.Office.OUTLOOK.EXE.15");
        let text = bench.find(check).text;
        assert!(text.contains("In Outlook it is under File"), "{text}");
        assert!(text.ends_with("counts for all."), "{text}");
        bench.platform = Platform::Macos;
        let findings = examine(bench.patient());
        assert!(findings.iter().all(|finding| finding.check != check));
    }

    #[test]
    fn a_lost_registration_is_found() {
        let mut bench = Bench::new();
        let check = Check::Registration;
        *bench.system.registered.borrow_mut() = Availability::Available(Registered::No);
        assert_eq!(
            bench.verdict(check),
            (Verdict::Failed, Some(Fix::MakeDefault))
        );
        // The system registers an application there, not the application itself.
        bench.platform = Platform::Macos;
        assert_eq!(bench.verdict(check), (Verdict::Failed, None));
        bench.platform = Platform::Linux;
        *bench.system.registered.borrow_mut() =
            Availability::Available(Registered::Broken("/old is gone".to_owned()));
        let finding = bench.find(check);
        assert_eq!(finding.verdict, Verdict::Failed);
        assert!(finding.text.contains("/old is gone"), "{}", finding.text);
        *bench.system.registered.borrow_mut() = no();
        assert_eq!(bench.verdict(check), (Verdict::Unknown, None));

        let check = Check::OwnLinks;
        *bench.system.takes_own_links.borrow_mut() = Availability::Available(false);
        assert_eq!(
            bench.verdict(check),
            (Verdict::Failed, Some(Fix::MakeDefault))
        );
        *bench.system.takes_own_links.borrow_mut() = no();
        assert_eq!(bench.verdict(check), (Verdict::Unknown, None));
    }

    #[test]
    fn an_application_that_does_not_run_is_no_fault() {
        let bench = Bench::new();
        *bench.system.reach.borrow_mut() = Reach::NotRunning;
        assert_eq!(bench.verdict(Check::Application), (Verdict::Passed, None));
        *bench.system.reach.borrow_mut() = Reach::Silent("no answer".to_owned());
        assert_eq!(bench.verdict(Check::Application), (Verdict::Failed, None));
    }

    #[test]
    fn a_start_at_login_that_the_user_does_not_want_is_no_fault() {
        let bench = Bench::new();
        for (state, expected) in [
            (
                Availability::Available(AtLogin::Off),
                (Verdict::NotApplicable, Some(Fix::StartAtLogin)),
            ),
            (
                Availability::Available(AtLogin::Refused),
                (Verdict::Failed, Some(Fix::StartAtLogin)),
            ),
            (no(), (Verdict::NotApplicable, None)),
        ] {
            *bench.system.at_login.borrow_mut() = state;
            assert_eq!(bench.verdict(Check::Login), expected);
        }
    }

    #[test]
    fn settings_that_cannot_be_read_are_found_and_stay() {
        let bench = Bench::new();
        let check = Check::Settings;
        for (content, expected) in [
            (settings::write(&Settings::default()), Verdict::Passed),
            (b"{ no".to_vec(), Verdict::Failed),
            (br#"{ "schema_version": 9999 }"#.to_vec(), Verdict::Failed),
        ] {
            bench.store.replace(Record::Settings, &content).unwrap();
            assert_eq!(bench.verdict(check), (expected, None));
            let kept = bench.store.read(Record::Settings).unwrap();
            assert_eq!(kept, Some(content));
        }
    }

    #[test]
    fn a_browser_that_is_gone_is_found() {
        let mut bench = Bench::new();
        let gone = (Verdict::Failed, Some(Fix::ChooseBrowser));
        bench.settings.primary = Some(Target::browser("opera"));
        assert_eq!(bench.verdict(Check::Browsers), gone);
        assert!(
            bench
                .find(Check::Browsers)
                .text
                .starts_with("Your primary browser is not")
        );
        bench.settings.alternative = Target::private("opera");
        let text = bench.find(Check::Browsers).text;
        assert!(
            text.starts_with("Your primary and alternative browsers are"),
            "{text}"
        );

        bench.settings.alternative = Target::Prompt;
        bench.settings.primary = Some(Target::profile("chrome", "Profile 9"));
        assert_eq!(bench.verdict(Check::Browsers), gone);
        bench.settings.primary = Some(Target::app("mail"));
        assert_eq!(bench.verdict(Check::Browsers), gone);
        bench.system.apps.borrow_mut().push(app("mail", "Mail"));
        assert_eq!(bench.verdict(Check::Browsers), (Verdict::Passed, None));

        let mut terminal = browser("term", "Terminal", Family::Other);
        terminal.is_browser = false;
        bench.system.browsers.borrow_mut().push(terminal.clone());
        let text = bench.find(Check::Browsers).text;
        assert_eq!(text, "Found: Firefox, Chrome, Safari.");
        *bench.system.browsers.borrow_mut() = vec![terminal];
        assert_eq!(bench.verdict(Check::Browsers), (Verdict::Failed, None));
        assert_eq!(
            bench.verdict(Check::Profiles),
            (Verdict::NotApplicable, None)
        );
    }

    #[test]
    fn a_browser_whose_extension_cannot_ask_is_named() {
        let mut bench = Bench::new();
        bench.settings.links.extension = true;
        let found = bench.find(Check::Extension);
        assert_eq!(found.verdict, Verdict::Failed);
        let browsers = bench.system.browsers.borrow().clone();
        bench.system.set(&browsers);
        let found = bench.find(Check::Extension);
        assert_eq!(found.verdict, Verdict::Passed);
        let expected = "The extension can ask Viareto in Firefox, Chrome.";
        assert_eq!(found.text, expected);
        *bench.system.no_page_host.borrow_mut() = Some("it comes from Snap".to_owned());
        let found = bench.find(Check::Extension);
        assert_eq!(found.verdict, Verdict::Passed);
        assert!(
            found
                .text
                .ends_with("Firefox cannot ask: it comes from Snap."),
            "{}",
            found.text
        );
    }

    #[test]
    fn the_file_with_browsers_says_what_it_changes() {
        let bench = Bench::new();
        let say = |content: &str| {
            let content = content.as_bytes();
            bench.store.replace(Record::Browsers, content).unwrap();
            let found = bench.find(Check::BrowserFile);
            (found.verdict, found.text)
        };
        let (verdict, text) = say(r#"{"schema_version":1,"browsers":[
            {"key":"mine","family":"chromium","macos":["com.example.mine"]},
            {"key":"zen","family":"firefox"}
        ]}"#);
        assert_eq!(verdict, Verdict::Passed);
        let expected =
            "Your file browsers.json adds mine and replaces what Viareto knows about zen.";
        assert_eq!(text, expected);
        let (verdict, _) = say(r#"{"schema_version":1,"browsers":[]}"#);
        assert_eq!(verdict, Verdict::Passed);
        for (content, why) in [
            ("{", "EOF"),
            (r#"{"schema_version":2,"browsers":[]}"#, "version 2"),
            (r#"{"schema_version":1,"browsers":[{"key":"x"}]}"#, "family"),
            (
                r#"{"schema_version":1,"browsers":[{"key":"x","family":"chromium","colour":1}]}"#,
                "colour",
            ),
        ] {
            let (verdict, text) = say(content);
            assert_eq!(verdict, Verdict::Failed, "{content}");
            assert!(text.contains(why), "{text}");
        }
    }

    #[test]
    fn the_workspaces_of_slack_are_looked_at_where_it_is_installed() {
        let mut bench = Bench::new();
        let app = slack(&[("T1", "acme", "Acme")]);
        let taken = ("slack".to_owned(), app.id.clone());
        bench.system.schemes.borrow_mut().push(taken);
        bench.system.apps.borrow_mut().push(app);
        let found = bench.find(Check::Workspaces);
        assert_eq!((found.verdict, found.fix), (Verdict::Passed, None));
        // A name of a workspace is nothing for a report.
        assert!(!found.text.contains("Acme"));
        let set = |workspaces| bench.system.apps.borrow_mut()[0].workspaces = workspaces;
        set(Workspaces::Known(Vec::new()));
        let nobody = (Verdict::NotApplicable, None);
        assert_eq!(bench.verdict(Check::Workspaces), nobody);
        set(Workspaces::Unknown(ProfilesUnknown::Unreadable));
        assert_eq!(bench.verdict(Check::Workspaces), (Verdict::Failed, None));
        set(Workspaces::Unknown(ProfilesUnknown::NotPermitted));
        assert_eq!(bench.verdict(Check::Workspaces), (Verdict::Failed, None));
        bench.platform = Platform::Macos;
        let refused = (Verdict::Failed, Some(Fix::OpenPermissions));
        assert_eq!(bench.verdict(Check::Workspaces), refused);
    }

    #[test]
    fn profiles_that_nobody_may_read_are_found() {
        let mut bench = Bench::new();
        let unknown = |why| {
            for browser in bench.system.browsers.borrow_mut().iter_mut() {
                browser.profiles_unknown = Some(why);
            }
        };
        unknown(ProfilesUnknown::NotPermitted);
        let finding = bench.find(Check::Profiles);
        assert_eq!((finding.verdict, finding.fix), (Verdict::Failed, None));
        // Safari has no profiles that a link could go to.
        assert!(
            finding.text.contains(": Firefox, Chrome."),
            "{}",
            finding.text
        );
        unknown(ProfilesUnknown::Unreadable);
        assert_eq!(bench.verdict(Check::Profiles), (Verdict::Failed, None));
        unknown(ProfilesUnknown::NotPermitted);
        bench.platform = Platform::Macos;
        assert_eq!(
            bench.verdict(Check::Profiles),
            (Verdict::Failed, Some(Fix::OpenPermissions))
        );
        *bench.system.browsers.borrow_mut() = vec![browser("safari", "Safari", Family::Safari)];
        assert_eq!(
            bench.verdict(Check::Profiles),
            (Verdict::NotApplicable, None)
        );
    }

    #[test]
    fn a_rule_for_a_title_needs_a_title() {
        let mut bench = Bench::new();
        let mut rule = Rule::new("a", "Acme", Target::Prompt);
        rule.matchers = vec![Matcher::new(MatcherKind::WindowTitle, &["Acme"])];
        bench.settings.rules = vec![rule];
        for (access, verdict) in [
            (TitleAccess::Open, (Verdict::Passed, None)),
            (
                TitleAccess::Asks("Accessibility"),
                (Verdict::Failed, Some(Fix::AllowTitles)),
            ),
            (
                TitleAccess::Never("the desktop does not tell it"),
                (Verdict::NotApplicable, None),
            ),
        ] {
            bench.system.titles.set(access);
            assert_eq!(bench.verdict(Check::WindowTitles), verdict);
        }
        let mut patient = bench.patient();
        patient.titles = None;
        let mut findings = examine(patient).into_iter();
        let finding = findings.find(|one| one.check == Check::WindowTitles);
        assert_eq!(finding.map(|one| one.verdict), Some(Verdict::Unknown));
        assert_eq!(bench.system.titles_read.get(), 0, "nobody clicked");

        // The check of the rules says what cannot be known.
        bench
            .system
            .titles
            .set(TitleAccess::Never("the desktop does not tell it"));
        let rules = (Verdict::Failed, Some(Fix::ShowRules));
        assert_eq!(bench.verdict(Check::Rules), rules);
        bench.system.titles.set(TitleAccess::Open);
        assert_eq!(bench.verdict(Check::Rules), (Verdict::Passed, None));
        *bench.system.keys.borrow_mut() = no();
        assert_eq!(bench.verdict(Check::Rules), (Verdict::Passed, None));
        bench.settings.rules[0].matchers = vec![Matcher::new(MatcherKind::Keys, &["none"])];
        assert_eq!(bench.verdict(Check::Rules), rules);
    }

    #[test]
    fn what_the_desktop_does_not_have_is_no_fault() {
        let bench = Bench::new();
        *bench.system.keys.borrow_mut() = no();
        assert_eq!(
            bench.verdict(Check::HeldKeys),
            (Verdict::NotApplicable, None)
        );
        *bench.system.picker.borrow_mut() = Availability::Available(PickerPlace::ByDesktop);
        assert_eq!(bench.verdict(Check::Picker), (Verdict::Passed, None));
        *bench.system.picker.borrow_mut() = no();
        assert_eq!(bench.verdict(Check::Picker), (Verdict::NotApplicable, None));
        let mut texts = Vec::new();
        for guesses in [Guesses::Never, Guesses::Sometimes, Guesses::Mostly] {
            bench.system.guesses.set(guesses);
            let finding = bench.find(Check::SourceApp);
            assert_eq!(finding.verdict, Verdict::Passed);
            texts.push(finding.text);
        }
        texts.dedup();
        assert_eq!(texts.len(), 3);
    }

    #[test]
    fn rules_that_open_nothing_are_counted() {
        let mut bench = Bench::new();
        let check = Check::Rules;
        assert_eq!(bench.verdict(check), (Verdict::NotApplicable, None));
        let rule = |id: &str, kind: MatcherKind, value: &str, target: Target| {
            let mut rule = Rule::new(id, id.to_uppercase(), target);
            rule.matchers = vec![Matcher::new(kind, &[value])];
            rule
        };
        // It takes too much, and the user may want that.
        let wide = rule("a", MatcherKind::Contains, "x", Target::Prompt);
        bench.settings.rules = vec![wide];
        assert_eq!(bench.verdict(check), (Verdict::Passed, None));

        let gone = Target::browser("gone");
        let dead = rule("b", MatcherKind::Regex, "^https://x", Target::Prompt);
        let mut off = rule("off", MatcherKind::Domain, "off.example", gone.clone());
        off.enabled = false;
        bench.settings.rules.extend([dead, off]);
        for number in 0..5 {
            let (id, host) = (format!("r{number}"), format!("r{number}.example"));
            let lost = rule(&id, MatcherKind::Domain, &host, gone.clone());
            bench.settings.rules.push(lost);
        }
        let finding = bench.find(check);
        assert_eq!(finding.verdict, Verdict::Failed);
        assert_eq!(finding.fix, Some(Fix::ShowRules));
        assert_eq!(
            finding.text,
            "The links of 5 rules open elsewhere, because their destinations cannot be used: \
             “R0”, “R1”, “R2” and 2 more. No link can match one rule: “B”."
        );
    }

    #[test]
    fn copied_links_count_only_when_the_user_wants_them() {
        let mut bench = Bench::new();
        bench.settings.clipboard.clean = true;
        assert_eq!(bench.verdict(Check::Clipboard), (Verdict::Passed, None));
        bench.system.copies_unseen.set(Some("nobody tells"));
        assert_eq!(
            bench.verdict(Check::Clipboard),
            (Verdict::Failed, Some(Fix::ClipboardOptions))
        );
        bench.settings.clipboard.clean = false;
        assert_eq!(
            bench.verdict(Check::Clipboard),
            (Verdict::NotApplicable, None)
        );
    }

    #[test]
    fn a_test_link_says_where_the_system_saw_it() {
        let bench = Bench::new();
        let from = |confidence| {
            *bench.system.source.borrow_mut() = Source::Known(SourceApp {
                id: "terminal".into(),
                name: "Terminal".to_owned(),
                confidence,
            });
            bench.test_link()
        };
        let certain = from(Confidence::Certain);
        assert_eq!(certain.verdict, Verdict::Passed);
        assert!(certain.text.ends_with("it came from Terminal."));
        let likely = from(Confidence::Likely);
        assert_eq!(likely.verdict, Verdict::Passed);
        assert!(likely.text.contains("took Terminal for the app"));
        assert!(bench.system.trials.borrow().is_empty());
        assert!(bench.system.launched.borrow().is_empty());
    }

    #[test]
    fn a_test_link_that_does_not_arrive_is_a_fault() {
        let bench = Bench::new();
        bench.system.delivers.set(false);
        assert_eq!(bench.test_link().verdict, Verdict::Failed);
        let links = bench.system.handed_over.borrow().clone();
        assert_eq!(links.len(), 1);
        // It can still come, and then it is no link for a browser.
        let mut late = vec![links[0].to_string()];
        let source = bench.system.source.borrow().clone();
        crate::trial::take(&mut late, &source, &bench.system);
        assert!(late.is_empty());
    }

    #[test]
    fn no_test_link_goes_to_another_browser() {
        let bench = Bench::new();
        *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
            http: Some("firefox".into()),
            https: Some("firefox".into()),
        });
        let finding = bench.test_link();
        assert_eq!(finding.verdict, Verdict::Failed);
        assert_eq!(finding.fix, Some(Fix::MakeDefault));
        assert!(
            finding.text.starts_with("The link was not sent. Firefox"),
            "{}",
            finding.text
        );
        assert!(bench.system.handed_over.borrow().is_empty());
    }

    #[test]
    fn a_fix_says_what_to_do_in_a_terminal() {
        for platform in Platform::ALL {
            for fix in [
                Fix::MakeDefault,
                Fix::StartAtLogin,
                Fix::OpenPermissions,
                Fix::ChooseBrowser,
                Fix::ShowRules,
                Fix::ClipboardOptions,
            ] {
                assert!(fix.advice(platform).ends_with(['.', 't', 'k']));
            }
        }
        assert_eq!(Fix::MakeDefault.command(Platform::Macos), None);
        assert!(Fix::MakeDefault.command(Platform::Linux).is_some());
    }
}
