//! The settings window: its pages, and what a change in it means.
//!
//! Every setting of the file has one row here, except those that
//! `tests::NOT_IN_THE_WINDOW` names. A row that needs something the platform
//! does not have is left out; the feature ledger knows which.

use std::path::PathBuf;
use std::sync::{Arc, Weak};

use viareto_core::catalog::is_built;
use viareto_core::checks::Fix;
use viareto_core::choice::{self, Choice as Listed, LetterProblem};
use viareto_core::feature::Platform;
use viareto_core::import::Tool;
use viareto_core::links::expand::ShortHost;
use viareto_core::managed::Permission;
use viareto_core::ports::{App, AtLogin, DataAccess, LaunchScript, TitleAccess};
use viareto_core::request::Key as HeldKey;
use viareto_core::rules::file::Import;
use viareto_core::rules::{Rule, duplicate, fresh_id, move_before};
use viareto_core::say;
use viareto_core::services::Service;
use viareto_core::settings::{IconSize, Layout, Level, Settings, TrayIcon, Use};
use viareto_core::shortcuts::{Command, Shortcut};
use viareto_core::sync::{Folder, Renamed};
use viareto_core::target::{AppId, Browser, Launch, ProfilesUnknown, Target};
use viareto_core::text::{self, LANGUAGES};
use viareto_ui_model::{
    Alert, Button, ButtonLook, ButtonRole, Change, Choice, Content, Control, Dialog, FileDialog,
    FileUse, Form, Icon, Item, Items, Key, Page, Reorder, Row, Search, Section, SelectedPath,
    Sheet, Symbol, TextField, TextKind, Tone,
};

use super::diagnostics::{CHECK_AGAIN, DIAGNOSTICS, Diagnostics, SEND_TEST_LINK};
use super::modes::{self, Draft, Edited, Gone, MODES, Moment};
use super::registration::{self, Attempt, BECOME_DEFAULT};
use super::rules::{self, RULES, Taken};
use super::services::{self, APPS};
use super::shortcuts::{self, Shortcuts};
use super::{folder, launch, managed, place, several};
use crate::work::{Job, Seen};

#[cfg(any(test, sells))]
mod store;
#[cfg(any(test, paddle))]
mod updates;

pub const GENERAL: &str = "general";
const BROWSERS: &str = "browsers";
const PICKER: &str = "picker";
const LINKS: &str = "links";
const SHORTCUTS: &str = "shortcuts";
const ADVANCED: &str = "advanced";
const PAGES: [&str; 10] = [
    GENERAL,
    BROWSERS,
    PICKER,
    LINKS,
    APPS,
    RULES,
    MODES,
    SHORTCUTS,
    DIAGNOSTICS,
    ADVANCED,
];

const PRIMARY: &str = "primary";
const ALTERNATIVE: &str = "alternative";
const ALTERNATIVE_KEY: &str = "alternative-key";
const START_AT_LOGIN: &str = "start-at-login";
const LANGUAGE: &str = "language";
const SYSTEM: &str = "system";
const TRAY_STYLE: &str = "tray-style";
const ICON_SIZE: &str = "icon-size";
const LAYOUT: &str = "layout";
const NAMES: &str = "names";
const SHOWN: &str = "shown";
const EXPAND_HOSTS: &str = "expand-hosts";
const EXTENSION: &str = "answer-extension";
const FOR_EXTENSION: &str = "for-extension";
const FORGET_MISSING: &str = "forget-missing";
const USE_MENUS: &str = "use-menus";
const OPEN_PERMISSIONS: &str = "open-permissions";
const ALLOW_FOLDER: &str = "allow-folder";
/// The panel for the folder of a browser.
const PROFILES_FOLDER: &str = "profiles-folder";
const ADD_SCRIPT: &str = "add-script";
const SHOW_SCRIPT: &str = "show-script";
/// The panel for the folder of the script.
const SCRIPT_FOLDER: &str = "script-folder";
const ADD_HOST: &str = "add-host";
/// In the menu of a browser.
const LAUNCH: &str = "arguments";
const SAVE_LAUNCH: &str = "save-arguments";
const RUN_SCRIPT: &str = "run-script";
const SCRIPT: &str = "script";
const EDIT_SCRIPT: &str = "edit-script";
/// See [`Window::ask_about_history`].
pub const KEEP_HISTORY: &str = "keep-history";
const CLEAR_HISTORY: &str = "clear-history";
const DELETE_DATA: &str = "delete-data";
const FEEDBACK: &str = "feedback";
const PRIVACY: &str = "privacy";
const REPORT: &str = "show-report";
const COPY_REPORT: &str = "copy-report";
const WELCOME: &str = "show-welcome";
const WARN: &str = "warn-default";
const LINK_NOTICES: &str = "link-notices";
const GIVE_BACK: &str = "give-back";

// The dialogs.
const APP_FILE: &str = "app-file";
pub const CANCEL: &str = "cancel";
const DELETE: &str = "delete";
const HOST: &str = "host";
const ADD: &str = "add";
const REMOVE_RULES: &str = "remove-rules";
const GIVE: &str = "give";
pub const CLOSE: &str = "close";

/// The options for what the user copies, a section on the page [`LINKS`].
const COPIED: &str = "copied";
/// The options for the notices about links, a part of the page General.
const NOTICES: &str = "notices";

/// A setting that is on or off.
struct Toggle {
    /// The page, [`COPIED`] or [`NOTICES`].
    page: &'static str,
    /// Its record in the feature ledger.
    feature: &'static str,
    key: &'static str,
    /// The same in the settings file.
    option: &'static str,
    label: super::Label,
    help: Option<super::Label>,
    words: super::Label,
    get: fn(&Settings) -> bool,
    set: fn(&mut Settings, bool),
}

const TOGGLES: [Toggle; 19] = [
    Toggle {
        page: NOTICES,
        feature: "routing.notices",
        key: "full-address",
        option: "notices.full_address",
        label: || say!("set-full-address"),
        help: Some(|| say!("set-full-address-help")),
        words: || say!("set-full-address-search"),
        get: |settings| settings.notices.full_address,
        set: |settings, on| settings.notices.full_address = on,
    },
    Toggle {
        page: GENERAL,
        feature: "tray.hide-icon",
        key: "tray-visible",
        option: "tray.hidden",
        label: || say!("set-tray-visible"),
        help: Some(|| say!("set-tray-visible-help")),
        words: || say!("set-tray-visible-search"),
        get: |settings| !settings.tray.hidden,
        set: |settings, on| settings.tray.hidden = !on,
    },
    Toggle {
        page: PICKER,
        feature: "picker.appearance",
        key: NAMES,
        option: "picker.names",
        label: || say!("set-names"),
        help: None,
        words: || say!("set-names-search"),
        get: |settings| settings.picker.names,
        set: |settings, on| settings.picker.names = on,
    },
    Toggle {
        page: PICKER,
        feature: "picker.appearance",
        key: "link",
        option: "picker.link",
        label: || say!("set-link"),
        help: None,
        words: || say!("set-link-search"),
        get: |settings| settings.picker.link,
        set: |settings, on| settings.picker.link = on,
    },
    Toggle {
        page: PICKER,
        feature: "browsers.profiles",
        key: "badges",
        option: "picker.badges",
        label: || say!("set-badges"),
        help: None,
        words: || say!("set-badges-search"),
        get: |settings| settings.picker.badges,
        set: |settings, on| settings.picker.badges = on,
    },
    Toggle {
        page: PICKER,
        feature: "picker.last-choice",
        key: "last-choice",
        option: "picker.last_choice",
        label: || say!("set-last-choice"),
        help: Some(|| say!("set-last-choice-help")),
        words: || say!("set-last-choice-search"),
        get: |settings| settings.picker.last_choice,
        set: |settings, on| settings.picker.last_choice = on,
    },
    Toggle {
        page: PICKER,
        feature: "picker.prompt",
        key: "running-only",
        option: "picker.running_only",
        label: || say!("set-running-only"),
        help: Some(|| say!("set-running-only-help")),
        words: || say!("set-running-only-search"),
        get: |settings| settings.picker.running_only,
        set: |settings, on| settings.picker.running_only = on,
    },
    Toggle {
        page: PICKER,
        feature: "picker.skip-when-locked",
        key: "skip-when-locked",
        option: "picker.skip_when_locked",
        label: || say!("set-skip-when-locked"),
        help: Some(|| say!("set-skip-when-locked-help")),
        words: || say!("set-skip-when-locked-search"),
        get: |settings| settings.picker.skip_when_locked,
        set: |settings, on| settings.picker.skip_when_locked = on,
    },
    Toggle {
        page: PICKER,
        // The extension sends its links this way, and it works where the
        // record of the extension still has a browser to come.
        feature: "integration.url-scheme",
        key: FOR_EXTENSION,
        option: "picker.for_extension",
        label: || say!("set-for-extension"),
        help: Some(|| say!("set-for-extension-help")),
        words: || say!("set-for-extension-search"),
        get: |settings| settings.picker.for_extension,
        set: |settings, on| settings.picker.for_extension = on,
    },
    Toggle {
        page: LINKS,
        feature: "links.unwrap",
        key: "unwrap",
        option: "links.unwrap",
        label: || say!("set-unwrap"),
        help: Some(|| say!("set-unwrap-help")),
        words: || say!("set-unwrap-search"),
        get: |settings| settings.links.unwrap,
        set: |settings, on| settings.links.unwrap = on,
    },
    Toggle {
        page: LINKS,
        feature: "links.unwrap",
        key: "open-protected",
        option: "links.open_protected",
        label: || say!("set-open-protected"),
        help: Some(|| say!("set-open-protected-help")),
        words: || say!("set-open-protected-search"),
        get: |settings| settings.links.open_protected,
        set: |settings, on| settings.links.open_protected = on,
    },
    Toggle {
        page: LINKS,
        feature: "links.expand",
        key: "expand",
        option: "links.expand",
        label: || say!("set-expand"),
        help: Some(|| say!("set-expand-help")),
        words: || say!("set-expand-search"),
        get: |settings| settings.links.expand,
        set: |settings, on| settings.links.expand = on,
    },
    Toggle {
        page: LINKS,
        feature: "links.tracking",
        key: "clean",
        option: "links.clean",
        label: || say!("set-clean"),
        help: None,
        words: || say!("set-clean-search"),
        get: |settings| settings.links.clean,
        set: |settings, on| settings.links.clean = on,
    },
    Toggle {
        page: LINKS,
        feature: "links.https",
        key: "https",
        option: "links.https",
        label: || say!("set-https"),
        help: Some(|| say!("set-https-help")),
        words: || say!("set-https-search"),
        get: |settings| settings.links.https,
        set: |settings, on| settings.links.https = on,
    },
    Toggle {
        page: LINKS,
        // The extension is a part of the scheme, as above.
        feature: "integration.url-scheme",
        key: EXTENSION,
        option: "links.extension",
        label: || say!("set-answer-extension"),
        help: Some(|| say!("set-answer-extension-help")),
        words: || say!("set-answer-extension-search"),
        get: |settings| settings.links.extension,
        set: |settings, on| settings.links.extension = on,
    },
    Toggle {
        page: COPIED,
        feature: "clipboard.clean-links",
        key: "clean-copied",
        option: "clipboard.clean",
        label: || say!("set-clean-copied"),
        help: None,
        words: || say!("set-clean-copied-search"),
        get: |settings| settings.clipboard.clean,
        set: |settings, on| settings.clipboard.clean = on,
    },
    Toggle {
        page: COPIED,
        feature: "clipboard.mailto",
        key: "strip-mailto",
        option: "clipboard.mail",
        label: || say!("set-strip-mailto"),
        help: None,
        words: || say!("set-strip-mailto-search"),
        get: |settings| settings.clipboard.mail,
        set: |settings, on| settings.clipboard.mail = on,
    },
    Toggle {
        page: COPIED,
        feature: "clipboard.music-links",
        key: "convert-music",
        option: "clipboard.music",
        label: || say!("set-convert-music"),
        help: Some(|| say!("set-convert-music-help")),
        words: || say!("set-convert-music-search"),
        get: |settings| settings.clipboard.music,
        set: |settings, on| settings.clipboard.music = on,
    },
    Toggle {
        page: ADVANCED,
        feature: "history.recent",
        key: KEEP_HISTORY,
        option: "history.keep",
        label: || say!("set-keep-history"),
        help: Some(|| say!("set-keep-history-help")),
        words: || say!("set-keep-history-search"),
        get: |settings| settings.history.keep,
        set: |settings, on| settings.history.keep = on,
    },
];

pub type Edit = Box<dyn FnOnce(&mut Settings)>;

/// What the user wants beyond the window itself.
pub enum Wish {
    #[cfg(any(test, sells))]
    Store(crate::shop::Wish),
    #[cfg(any(test, paddle))]
    Updater(crate::updates::Wish),
    Nothing,
    Change(Edit),
    BecomeDefault,
    /// Asks the user before [`Wish::GiveBack`], with the names of the browsers.
    AskToGiveBack,
    /// Gives the links to the browsers from before, to remove Viareto.
    GiveBack,
    StartAtLogin(bool),
    DeleteAll,
    ClearHistory,
    Feedback,
    /// Shows what Viareto stores and sends, on a page of the project.
    Privacy,
    /// Shows the report about this computer.
    Report,
    /// Lets the system ask whether Viareto may read the titles of windows.
    AskForTitles,
    /// Uses the menu of Safari, where its profiles are.
    UseMenus,
    /// Reads the profiles of a browser in the folder that the user has chosen.
    AllowFolder {
        wanted: PathBuf,
        chosen: SelectedPath,
    },
    /// Saves the script that starts browsers with arguments.
    AddScript(SelectedPath),
    /// Shows the window of the first start.
    Welcome,
    /// Opens the editor for the rule with this identity, or for a new one.
    EditRule(Option<String>),
    /// Opens the editor for the script of every link.
    EditScript,
    /// Finds out which app is at this path.
    NameApp(SelectedPath),
    ReadRules {
        files: Vec<SelectedPath>,
        tool: Option<Tool>,
    },
    WriteRules(SelectedPath),
    /// Work with the folder for several computers.
    Job(Job),
    /// Keeps the settings on this computer only.
    LeaveFolder,
    /// Makes these keys the shortcut of a command, if they are free.
    Record(Command, Shortcut),
    /// Opens the dialog of a desktop that assigns the keys.
    ChooseKeys,
    /// Examines everything that a link needs.
    Examine,
    SendTestLink,
    /// Switches the mode.
    Mode(modes::Wish),
}

fn change(edit: impl FnOnce(&mut Settings) + 'static) -> Wish {
    Wish::Change(Box::new(edit))
}

enum Open {
    DeleteAll,
    /// The names of the browsers that get the links back.
    GiveBack(Vec<String>),
    /// The history is off now and still has this many links.
    History(usize),
    /// The app for the links of a service.
    AppFor(&'static Service),
    /// The host that the user types.
    Host {
        typed: String,
        problem: Option<String>,
    },
    /// The arguments for a browser of the list, while the user types them.
    Launch {
        target: Target,
        name: String,
        launch: Launch,
        needs_consent: bool,
    },
    RemoveRules,
    /// The report about this computer, before anybody else reads it.
    Report(String),
    /// The panel for the folder of several computers.
    ChooseFolder,
    /// The panel for the folder with the profiles of these browsers.
    ChooseProfiles {
        names: String,
        folder: PathBuf,
    },
    /// The panel for the script that starts browsers.
    ChooseScript(PathBuf),
    /// It has settings already.
    Folder(folder::Chosen),
    ImportFile,
    ExportFile,
    /// The rules of a file, before the user has agreed.
    Import(Box<Taken>),
    /// The mode that the user edits.
    Mode(Box<Draft>),
    /// Modes to delete that rules are limited to.
    DeleteModes(Gone),
    Failed {
        title: String,
        text: String,
    },
}

/// What the desktop can show.
#[derive(Clone, Copy, Debug)]
pub struct Desktop<'a> {
    pub platform: Platform,
    /// Whether there is a place for the icon.
    pub has_tray: bool,
    /// Why there are no notices.
    pub no_notices: Option<&'a str>,
    /// The folder with the settings of several computers.
    pub folder: Option<&'a Folder>,
}

/// What the window knows beside the settings.
pub struct Window {
    page: Key,
    selected: Vec<(&'static str, Vec<Key>)>,
    /// Letters that were refused, as the user typed them, by the place.
    refused: Vec<(String, String, LetterProblem)>,
    /// The service whose app the user has just chosen.
    naming: Option<&'static Service>,
    /// A slow inspection belongs to one choice in this window. A weak
    /// reference identifies it without keeping panel access alive.
    inspecting: Weak<SelectedPath>,
    open: Option<Open>,
    pub diagnostics: Diagnostics,
}

impl Window {
    /// `page` is the one that was open last.
    pub fn new(page: Option<&str>) -> Window {
        let page = page
            .filter(|page| PAGES.contains(page))
            .unwrap_or(GENERAL)
            .into();
        Window {
            page,
            selected: Vec::new(),
            refused: Vec::new(),
            naming: None,
            inspecting: Weak::new(),
            open: None,
            diagnostics: Diagnostics::default(),
        }
    }

    pub fn page(&self) -> &str {
        self.page.as_str()
    }

    /// Tells the user that a change was not saved.
    pub fn fail(&mut self, problem: String) {
        self.fail_with(not_saved(), problem);
    }

    pub fn fail_with(&mut self, title: String, text: String) {
        self.open = Some(Open::Failed { title, text });
    }

    /// The user has turned the history off, and it still has links.
    pub fn ask_about_history(&mut self, count: usize) {
        self.open = Some(Open::History(count));
    }

    pub fn show_report(&mut self, text: String) {
        self.open = Some(Open::Report(text));
    }

    /// A new window or a later choice retires the old inspection, even
    /// if the path happens to be the same.
    pub fn finish_inspection(&mut self, folder: &Arc<SelectedPath>) -> bool {
        if !self.inspecting.ptr_eq(&Arc::downgrade(folder)) {
            return false;
        }
        self.inspecting = Weak::new();
        self.open.is_none()
    }

    /// The folder that the user has chosen has settings already.
    pub fn ask_about_folder(&mut self, chosen: folder::Chosen) {
        self.open = Some(Open::Folder(chosen));
    }

    /// Asks whether these browsers get the links back.
    pub fn ask_to_give_back(&mut self, names: Vec<String>) {
        self.open = Some(Open::GiveBack(names));
    }

    /// Shows the rules from a file on their page.
    pub fn preview(&mut self, import: Import, settings: &Settings) {
        self.show_rules();
        self.open = Some(Open::Import(Box::new(Taken::new(import, settings))));
    }

    /// The app that the user has chosen in the panel.
    pub fn named(&mut self, found: Result<App, String>, seen: &Seen) -> Option<Edit> {
        let service = self.naming.take()?;
        match found.and_then(|app| place::target_for(app, seen)) {
            Ok(target) => Some(services::edit(service, Use::Target(target))),
            Err(problem) => {
                self.fail_with(place::not_usable(), problem);
                None
            }
        }
    }

    pub fn show_rules(&mut self) {
        self.page = RULES.into();
        self.refused.clear();
    }

    pub fn select_rule(&mut self, id: &str) {
        self.select(rules::LIST, vec![rules::key(id)]);
    }

    /// New rules can get another identity when they are saved. They stay
    /// selected.
    pub fn follow(&mut self, renamed: &[Renamed]) {
        for (old, new) in renamed {
            let keys = self.selected.iter_mut().flat_map(|(_, keys)| keys);
            for key in keys.filter(|key| **key == rules::key(old)) {
                *key = rules::key(new);
            }
        }
    }

    /// The apps that a dialog names, to be looked for.
    pub fn apps(&self) -> Vec<AppId> {
        match &self.open {
            Some(Open::Import(taken)) => rules::apps(&taken.import.rules).cloned().collect(),
            Some(Open::Mode(draft)) => draft.targets().flat_map(rules::apps_of).cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// A delayed import or confirmation cannot edit a suspended rule.
    pub fn suspend_rules(&mut self) {
        if matches!(
            self.open,
            Some(Open::Import(_) | Open::RemoveRules | Open::ImportFile | Open::ExportFile)
        ) {
            self.open = None;
        }
    }

    /// Closes the dialog in front. `false` when there is none, so the window
    /// itself closes.
    pub fn dismiss(&mut self) -> bool {
        self.open.take().is_some()
    }

    // The description.

    pub fn describe(
        &self,
        settings: &Settings,
        seen: &Seen,
        attempt: &Attempt,
        shortcuts: &Shortcuts,
        desktop: Desktop<'_>,
        moment: Moment<'_>,
    ) -> (Content, Option<Dialog>) {
        let platform = desktop.platform;
        let view = seen.choices(settings).view(settings);
        let form = Form {
            title: say!("settings-title"),
            page: self.page.clone(),
            pages: PAGES
                .into_iter()
                .filter(|&page| match page {
                    SHORTCUTS => is_built("settings.shortcuts", platform),
                    MODES => is_built("routing.modes", platform),
                    _ => true,
                })
                .map(|page| {
                    let (label, symbol, mut sections) = match page {
                        GENERAL => (
                            say!("page-general"),
                            Symbol::Settings,
                            general(settings, seen, attempt, desktop),
                        ),
                        BROWSERS => (
                            say!("page-browsers"),
                            Symbol::Browser,
                            self.browsers(settings, &view, seen, platform, moment),
                        ),
                        PICKER => (
                            say!("page-picker"),
                            Symbol::Ask,
                            picker(settings, seen, platform),
                        ),
                        LINKS => (
                            say!("page-links"),
                            Symbol::Link,
                            self.links(settings, seen, platform),
                        ),
                        APPS => (
                            say!("page-apps"),
                            Symbol::App,
                            services::describe(&view, seen, platform),
                        ),
                        RULES if seen.edition.limited() => (
                            say!("page-rules"),
                            Symbol::Rule,
                            vec![Section::new(vec![free_mode(
                                "license",
                                say!("store-rules-help"),
                            )])],
                        ),
                        RULES => (
                            say!("page-rules"),
                            Symbol::Rule,
                            rules::describe(settings, seen, self.selected(rules::LIST), platform),
                        ),
                        MODES => {
                            let selected = self.selected(modes::LIST);
                            let sections = modes::describe(&view, seen, selected, platform, moment);
                            (say!("page-modes"), Symbol::Mode, sections)
                        }
                        SHORTCUTS => (
                            say!("page-shortcuts"),
                            Symbol::Keyboard,
                            shortcuts.describe(settings, platform),
                        ),
                        DIAGNOSTICS => (
                            say!("page-diagnostics"),
                            Symbol::Diagnostics,
                            self.diagnostics.describe(attempt, platform),
                        ),
                        _ => (
                            say!("page-advanced"),
                            Symbol::Advanced,
                            advanced(settings, desktop),
                        ),
                    };
                    #[cfg(any(test, sells))]
                    if page == GENERAL {
                        store::add(&mut sections, seen, platform, moment);
                    }
                    #[cfg(any(test, paddle))]
                    if page == GENERAL
                        && let Some(updates) = &seen.updates
                    {
                        sections.push(updates::section(updates, moment));
                    }
                    managed::lock(&mut sections, settings);
                    Page::new(page, label, sections).icon(Icon::Symbol(symbol))
                })
                .collect(),
            // A window with a toolbar of panes has no search on macOS.
            search: (platform != Platform::Macos)
                .then(|| Search::new(say!("settings-search"), say!("settings-search-none"))),
            buttons: Vec::new(),
            reveal: None,
        };
        let dialog = self
            .open
            .as_ref()
            .map(|open| dialog(open, &view, seen, desktop));
        (Content::Form(form), dialog)
    }

    fn browsers(
        &self,
        saved: &Settings,
        settings: &Settings,
        seen: &Seen,
        platform: Platform,
        moment: Moment<'_>,
    ) -> Vec<Section> {
        let list = seen.destinations(settings);
        let mut help = if seen.edition.limited() {
            say!("store-primary-help")
        } else {
            say!("primary-help")
        };
        if let Some(instead) = modes::instead(settings, seen, moment) {
            help.push(' ');
            help.push_str(&instead);
        }
        let below = |key: &'static str, target: &Target| {
            let field = several_field(key, target);
            several::rows(field, &list, self.selected(key), seen)
        };
        let mut rows = vec![primary(settings, &list, seen).help(&help)];
        if let Some(target) = &settings.primary {
            rows.extend(below(PRIMARY, target));
        }
        let label = say!("alternative-browser");
        rows.extend(match &seen.access.keys_unknown {
            None => {
                let target = &settings.alternative;
                let mut rows = vec![
                    destination(ALTERNATIVE, label, &list, Some(target), seen)
                        .help(say!("alternative-help"))
                        .words(&say!("alternative-search")),
                ];
                rows.extend(below(ALTERNATIVE, target));
                rows.push(alternative_key(settings, platform));
                rows
            }
            Some(why) => vec![note(
                "no-keys",
                label,
                Tone::Plain,
                &say!("alternative-not-here", why = why),
            )],
        });
        // Keep the entire saved order editable, even when only the first
        // two entries are in use. Editing one must not hide the rest on disk.
        let ordered = choice::all(saved, &seen.browsers);
        if seen.edition.limited() {
            let current = match list.as_slice() {
                [one] => say!("store-one-choice", browser = &one.name),
                [first, second] => say!(
                    "store-two-choices",
                    first = &first.name,
                    second = &second.name
                ),
                _ => String::new(),
            };
            let change = if !ordered.is_empty() && ordered.iter().all(|choice| !choice.shown) {
                say!("store-none-checked")
            } else {
                say!("store-choices-help")
            };
            let text = [current, change].join(" ");
            rows.push(free_mode("store-choices", text.trim().to_owned()));
        }
        let list = ordered;
        let mut sections = vec![Section::new(rows)];
        let reorder = match platform {
            Platform::Macos => {
                say!("shown-order-option")
            }
            Platform::Windows | Platform::Linux => {
                say!("shown-order-alt")
            }
        };
        let can_launch = settings.allows(Permission::LaunchArguments);
        let takes = |item: &Key| {
            let one = list.iter().find(|one| line_key(one) == *item);
            can_launch && one.is_some_and(|one| one.place.takes().arguments)
        };
        let mut edit = Button::new(LAUNCH, say!("arguments-edit"));
        edit.enabled = matches!(self.selected(SHOWN).as_slice(), [one] if takes(one));
        let lines = list.iter().map(|choice| self.line(choice, settings));
        let shown = Row::new(
            SHOWN,
            say!("shown-browsers"),
            Control::Items(Items {
                items: lines.collect(),
                selected: self.selected(SHOWN),
                empty: say!("shown-none"),
                reorder: Some(Reorder {
                    row_buttons: platform == Platform::Macos,
                    up: say!("move-up"),
                    down: say!("move-down"),
                }),
                buttons: list
                    .iter()
                    .any(|entry| entry.place.takes().arguments)
                    .then_some(edit)
                    .into_iter()
                    .collect(),
                ..Items::default()
            }),
        )
        .words(&say!("shown-search"));
        let letters = say!("shown-letters");
        sections.push(
            Section::new(vec![shown])
                .title(if seen.edition.limited() {
                    say!("store-saved-order")
                } else {
                    say!("shown-title")
                })
                .note([letters, reorder].join(" ")),
        );
        let mut notes: Vec<Row> = Vec::new();
        if let Some(problem) = seen.browser_problem() {
            notes.push(note(
                "no-browsers",
                say!("shown-problem"),
                Tone::Error,
                &problem,
            ));
        }
        if !seen.browsers.is_empty() {
            notes.extend(missing(settings, seen));
        }
        notes.extend(without_profiles(seen, platform));
        notes.extend(closed_containers(seen, settings));
        if !notes.is_empty() {
            sections.push(Section::new(notes));
        }
        sections
    }

    fn line(&self, listed: &Listed, settings: &Settings) -> Item {
        let place = place::key(&listed.place);
        let refused = self.refused.iter().find(|(key, ..)| *key == place);
        let key = line_key(listed);
        let letter = match refused {
            Some((_, typed, _)) => typed.clone(),
            None => listed.letter.map(String::from).unwrap_or_default(),
        };
        let mut item = Item::new(key.clone(), &listed.name);
        item.icon = Some(place::icon(&listed.place));
        item.badge = place::badge(&listed.place);
        item.problem = refused.map(|(.., problem)| problem.to_string());
        if listed.place.takes().arguments {
            let edit = viareto_ui_model::Command::new(key.part(LAUNCH), say!("arguments-edit"))
                .enabled(settings.allows(Permission::LaunchArguments));
            item.menu = vec![edit.into()];
            let launch = settings.launch_of(&listed.place.target());
            let launch = launch.filter(|launch| !launch.arguments.is_empty());
            item.detail = launch.map(|launch| match launch.confirmed {
                true => place::short(&launch.arguments.join(" "), 60),
                false => say!("arguments-wait"),
            });
        }
        item.rows = vec![
            Row::new(
                key.part("on"),
                say!("shown-switch", browser = &listed.name),
                Control::Switch(listed.shown),
            ),
            Row::new(
                key.part("letter"),
                say!("shown-letter", browser = &listed.name),
                Control::Text(TextField {
                    text: letter,
                    example: String::new(),
                    kind: TextKind::Letter,
                }),
            ),
        ];
        item
    }

    fn links(&self, settings: &Settings, seen: &Seen, platform: Platform) -> Vec<Section> {
        let mut rows = toggles(LINKS, settings, platform);
        for row in &mut rows {
            // Without the first one there is nothing the second could change.
            if row.key.as_str() == "open-protected" {
                row.enabled = settings.links.unwrap;
            }
        }
        let has_script = !settings.links.script.trim().is_empty();
        let mut script = Section::new(vec![
            Row::new(
                RUN_SCRIPT,
                say!("run-script"),
                Control::Switch(settings.links.run_script && has_script),
            )
            .words(&say!("run-script-search"))
            .enabled(has_script),
            Row::new(
                SCRIPT,
                say!("script"),
                Control::Buttons(vec![Button::new(
                    EDIT_SCRIPT,
                    if has_script {
                        say!("script-edit")
                    } else {
                        say!("script-write")
                    },
                )]),
            )
            .words(&say!("run-script-search")),
        ]);
        managed::forbid(&mut script.rows, Permission::Scripts, settings);
        let script = script.title(say!("script")).note(say!("script-note"));
        let hosts = settings.links.expand_hosts.iter().enumerate();
        let hosts = Row::new(
            EXPAND_HOSTS,
            say!("expand-hosts"),
            Control::Items(Items {
                items: hosts
                    .map(|(index, host)| Item::new(host_key(index), host))
                    .collect(),
                selected: self.selected(EXPAND_HOSTS),
                empty: say!("expand-hosts-none"),
                remove: Some(say!("remove")),
                buttons: vec![
                    Button::new(ADD_HOST, say!("add-more"))
                        .icon(Icon::Symbol(Symbol::Add))
                        .enabled(settings.links.expand),
                ],
                ..Items::default()
            }),
        )
        .words(&say!("expand-hosts-search"))
        .enabled(settings.links.expand);
        let mut sections = vec![
            Section::new(rows),
            Section::new(vec![hosts])
                .title(say!("expand-hosts-title"))
                .note(say!("expand-hosts-note")),
            script,
        ];
        let copied = match &seen.access.copies_unseen {
            None => Section::new(toggles(COPIED, settings, platform)).note(say!("copied-note")),
            Some(why) => Section::new(vec![note(
                "no-copies",
                say!("copied-label"),
                Tone::Plain,
                &say!("copied-not-here", why = why),
            )]),
        };
        sections.push(copied.title(say!("copied-title")));
        sections
    }

    fn selected(&self, list: &str) -> Vec<Key> {
        self.selected
            .iter()
            .find(|(of, _)| *of == list)
            .map(|(_, keys)| keys.clone())
            .unwrap_or_default()
    }

    // The changes. The application has checked that the control is there.

    /// What the user did in the rows of a destination that names several
    /// browsers.
    fn in_several(
        &mut self,
        key: &Key,
        change: &Change,
        settings: &Settings,
        seen: &Seen,
    ) -> Option<Wish> {
        let list = seen.destinations(settings);
        let fields = [
            (PRIMARY, settings.primary.as_ref()),
            (ALTERNATIVE, Some(&settings.alternative)),
        ];
        fields.into_iter().find_map(|(name, target)| {
            let field = several_field(name, target?);
            Some(match several::used(field, &list, key, change)? {
                several::Used::Selected(keys) => {
                    self.select(name, keys);
                    Wish::Nothing
                }
                several::Used::Changed(target, keys) => {
                    self.select(name, keys);
                    self::change(move |settings| match name {
                        PRIMARY => settings.primary = Some(target),
                        _ => settings.alternative = target,
                    })
                }
            })
        })
    }

    pub fn used(&mut self, key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Wish {
        if let Some(Open::Mode(draft)) = &mut self.open
            && key.as_str() != CANCEL
        {
            return match draft.used(key, change, settings, seen) {
                Edited::Nothing => Wish::Nothing,
                Edited::Save(edit) => {
                    self.open = None;
                    Wish::Change(edit)
                }
            };
        }
        if let Some(wish) = self.in_several(key, change, settings, seen) {
            return wish;
        }
        #[cfg(any(test, sells))]
        if matches!(change, Change::Pressed(_)) {
            if store::shows_offer(key) {
                return self.turn_to(GENERAL);
            }
            if let Some(wish) = store::pressed(key.as_str()) {
                return Wish::Store(wish);
            }
        }
        #[cfg(any(test, paddle))]
        if let Some(wish) = updates::used(key, change) {
            return Wish::Updater(wish);
        }
        match modes::used(key, change, &self.selected(modes::LIST), settings) {
            Some(modes::Used::Edit(draft)) => {
                self.open = Some(Open::Mode(draft));
                return Wish::Nothing;
            }
            Some(modes::Used::Ask(gone)) => {
                self.open = Some(Open::DeleteModes(gone));
                return Wish::Nothing;
            }
            Some(modes::Used::Wish(wish)) => return Wish::Mode(wish),
            Some(modes::Used::Change(edit)) => return Wish::Change(edit),
            None => {}
        }
        match change {
            Change::Pressed(_) if key.as_str() == FORGET_MISSING => {
                let browsers = seen.browsers.clone();
                self::change(move |settings| choice::forget_missing(settings, &browsers))
            }
            Change::Pressed(_) => match rules::setup(key, seen) {
                Some(wish) => wish,
                None if self.launch_pressed(key, settings, seen) => Wish::Nothing,
                None if self.folder_pressed(key, seen) => Wish::Nothing,
                None if key.as_str() == SAVE_LAUNCH => self.save_launch(seen),
                None => self.pressed(key.as_str(), settings),
            },
            Change::Switched(on)
                if [rules::TAKE_PRIMARY, rules::TAKE_LIST].contains(&key.as_str()) =>
            {
                if let Some(Open::Import(taken)) = &mut self.open {
                    match key.as_str() {
                        rules::TAKE_PRIMARY => taken.primary = *on,
                        _ => taken.list = *on,
                    }
                }
                Wish::Nothing
            }
            Change::Switched(on) if key.as_str() == launch::ALLOW => {
                if let Some(Open::Launch { launch, .. }) = &mut self.open {
                    launch.confirmed = *on;
                }
                Wish::Nothing
            }
            Change::Switched(on) if key.as_str() == START_AT_LOGIN => Wish::StartAtLogin(*on),
            Change::Switched(on) if key.as_str() == WARN => {
                let on = *on;
                self::change(move |settings| settings.default_browser.warn = on)
            }
            Change::Switched(on) if key.as_str() == RUN_SCRIPT => {
                let on = *on;
                self::change(move |settings| settings.links.run_script = on)
            }
            Change::Switched(on) => match rules::find(settings, key, Some(rules::ON)) {
                Some(rule) => {
                    let (id, on) = (rule.id.clone(), *on);
                    edit_rules(move |rules| {
                        if let Some(rule) = rules.iter_mut().find(|rule| rule.id == id) {
                            rule.enabled = on;
                        }
                    })
                }
                None => switched(key, *on, settings, seen),
            },
            Change::Chosen(chosen) => match services::find(key) {
                Some(service) if chosen.as_str() == place::CHOOSE_APP => {
                    self.open = Some(Open::AppFor(service));
                    Wish::Nothing
                }
                Some(service) => services::chosen(service, chosen, settings, seen)
                    .map_or(Wish::Nothing, |chosen| {
                        Wish::Change(services::edit(service, chosen))
                    }),
                None => choose(key.as_str(), chosen, settings, seen),
            },
            Change::Typed(text) => self.typed(key, text, settings, seen),
            Change::Selected(keys) => {
                for list in [SHOWN, EXPAND_HOSTS, rules::LIST, modes::LIST] {
                    if key.as_str() == list {
                        self.select(list, keys.clone());
                    }
                }
                Wish::Nothing
            }
            Change::Moved { item, before } if key.as_str() == rules::LIST => {
                let id = |key: &Key| rules::find(settings, key, None).map(|rule| rule.id.clone());
                let Some(rule) = id(item) else {
                    return Wish::Nothing;
                };
                let before = before.as_ref().and_then(id);
                edit_rules(move |rules| move_before(rules, &rule, before.as_deref()))
            }
            Change::Moved { item, before } => {
                // A drag or an arrow in a row can start without a selection.
                // Keep subsequent keyboard moves on that browser.
                if key.as_str() == SHOWN {
                    self.select(SHOWN, vec![item.clone()]);
                }
                moved(item, before.as_ref(), settings, seen)
            }
            Change::Removed(keys) if key.as_str() == rules::LIST => {
                self.select(rules::LIST, Vec::new());
                let gone = keys.clone();
                edit_rules(move |rules| {
                    rules.retain(|rule| rule.managed || !gone.contains(&rules::key(&rule.id)));
                })
            }
            Change::Removed(keys) => {
                self.select(EXPAND_HOSTS, Vec::new());
                let mut gone: Vec<String> = Vec::new();
                for (index, host) in settings.links.expand_hosts.iter().enumerate() {
                    if keys.contains(&host_key(index)) {
                        gone.push(host.clone());
                    }
                }
                self::change(move |settings| {
                    settings
                        .links
                        .expand_hosts
                        .retain(|host| !gone.contains(host));
                })
            }
            Change::Opened(item) => match rules::find(settings, item, None) {
                Some(rule) if rule.managed => Wish::Nothing,
                Some(rule) => Wish::EditRule(Some(rule.id.clone())),
                None => Wish::Nothing,
            },
            Change::Files(files) => {
                let open = self.open.take();
                if let Some(Open::ChooseProfiles { folder, .. }) = open {
                    let chosen = files.first().cloned();
                    return chosen.map_or(Wish::Nothing, |chosen| Wish::AllowFolder {
                        wanted: folder,
                        chosen,
                    });
                }
                if let Some(Open::ChooseScript(_)) = open {
                    let chosen = files.first().cloned();
                    return chosen.map_or(Wish::Nothing, Wish::AddScript);
                }
                if let Some(Open::AppFor(service)) = open
                    && let Some(file) = files.first()
                {
                    self.naming = Some(service);
                    return Wish::NameApp(file.clone());
                }
                match (key.as_str(), files.first()) {
                    (rules::IMPORT_FILE, Some(file)) => Wish::ReadRules {
                        files: vec![file.clone()],
                        tool: None,
                    },
                    (rules::EXPORT_FILE, Some(file)) => Wish::WriteRules(file.clone()),
                    (folder::FOLDER, Some(chosen)) => {
                        let folder = Arc::new(chosen.clone());
                        self.inspecting = Arc::downgrade(&folder);
                        Wish::Job(Job::LookIntoFolder(folder))
                    }
                    _ => Wish::Nothing,
                }
            }
            Change::Recorded(keys) => match (shortcuts::command(key), keys) {
                (Some(command), Some(keys)) => shortcuts::recorded(keys)
                    .map_or(Wish::Nothing, |keys| Wish::Record(command, keys)),
                (Some(command), None) => {
                    self::change(move |settings| settings.shortcuts.set(command, None))
                }
                (None, _) => Wish::Nothing,
            },
            // The sheet for a mode has the only times.
            Change::Copied(_) | Change::Timed(_) => Wish::Nothing,
        }
    }

    fn select(&mut self, list: &'static str, keys: Vec<Key>) {
        self.selected.retain(|(of, _)| *of != list);
        self.selected.push((list, keys));
    }

    /// The rule for a button below the list, or for an entry of the context
    /// menu.
    fn rule_for(&self, key: &str, entry: &str, settings: &Settings) -> Option<String> {
        let rule = match rules::find(settings, &key.into(), Some(entry)) {
            Some(rule) => rule,
            None => rules::find(settings, self.selected(rules::LIST).first()?, None)?,
        };
        Some(rule.id.clone())
    }

    fn duplicate(&mut self, id: String, settings: &Settings) -> Wish {
        self.select_rule(&fresh_id(&settings.rules));
        edit_rules(move |rules| {
            duplicate(rules, &id);
        })
    }

    fn pressed(&mut self, key: &str, settings: &Settings) -> Wish {
        if PAGES.contains(&key) {
            return self.turn_to(key);
        }
        match self.diagnostics.fix(key) {
            Some(Fix::MakeDefault) => return Wish::BecomeDefault,
            Some(Fix::StartAtLogin) => return Wish::StartAtLogin(true),
            Some(Fix::OpenPermissions(access)) => return Wish::Job(Job::OpenPermissions(access)),
            Some(Fix::AllowTitles) => return Wish::AskForTitles,
            Some(Fix::AllowMenus) => return Wish::UseMenus,
            Some(Fix::ChooseBrowser | Fix::ShowBrowsers) => return self.turn_to(BROWSERS),
            Some(Fix::ShowRules) => return self.turn_to(RULES),
            Some(Fix::ClipboardOptions) => return self.turn_to(LINKS),
            None => {}
        }
        if let Some(keep_rules) = Gone::answered(key)
            && let Some(Open::DeleteModes(gone)) = self.open.take()
        {
            return Wish::Change(gone.remove(keep_rules));
        }
        match key {
            BECOME_DEFAULT => return Wish::BecomeDefault,
            shortcuts::CHOOSE_KEYS => return Wish::ChooseKeys,
            FEEDBACK => return Wish::Feedback,
            PRIVACY => return Wish::Privacy,
            REPORT => return Wish::Report,
            COPY_REPORT => {
                if let Some(Open::Report(text)) = self.open.take() {
                    return Wish::Job(Job::Copy(text));
                }
            }
            OPEN_PERMISSIONS => {
                return Wish::Job(Job::OpenPermissions(DataAccess::BrowserProfiles));
            }
            USE_MENUS => return Wish::UseMenus,
            SHOW_SCRIPT => return Wish::Job(Job::ShowScript),
            WELCOME => return Wish::Welcome,
            CHECK_AGAIN => {
                self.diagnostics.wait();
                return Wish::Examine;
            }
            SEND_TEST_LINK if self.diagnostics.begin_test() => return Wish::SendTestLink,
            DELETE_DATA => {
                self.inspecting = Weak::new();
                self.open = Some(Open::DeleteAll);
            }
            folder::CHOOSE => {
                self.inspecting = Weak::new();
                self.open = Some(Open::ChooseFolder);
            }
            folder::LEAVE => return Wish::LeaveFolder,
            folder::TAKE | folder::TAKE_AND_ADD => {
                if let Some(Open::Folder(chosen)) = self.open.take() {
                    return chosen.answer(key).map_or(Wish::Nothing, Wish::Job);
                }
            }
            GIVE_BACK => return Wish::AskToGiveBack,
            GIVE => {
                self.open = None;
                return Wish::GiveBack;
            }
            ADD_HOST => {
                self.open = Some(Open::Host {
                    typed: String::new(),
                    problem: None,
                });
            }
            CANCEL | CLOSE => self.open = None,
            DELETE => {
                self.open = None;
                self.refused.clear();
                self.selected.clear();
                return Wish::DeleteAll;
            }
            CLEAR_HISTORY => {
                self.open = None;
                return Wish::ClearHistory;
            }
            ADD => return self.add_host(settings),
            EDIT_SCRIPT => return Wish::EditScript,
            rules::ADD => return Wish::EditRule(None),
            rules::IMPORT => self.open = Some(Open::ImportFile),
            rules::EXPORT => self.open = Some(Open::ExportFile),
            rules::REMOVE_ALL => self.open = Some(Open::RemoveRules),
            REMOVE_RULES => {
                self.open = None;
                // Those of the organization stay.
                return edit_rules(|rules| rules.retain(|rule| rule.managed));
            }
            rules::IMPORT_ADD => {
                if let Some(Open::Import(taken)) = self.open.take() {
                    return self::change(move |settings| taken.add_to(settings));
                }
            }
            key if key.ends_with(rules::EDIT_ONE) => {
                if let Some(id) = self.rule_for(key, rules::EDIT_ONE, settings) {
                    return Wish::EditRule(Some(id));
                }
            }
            key if key.ends_with(rules::DUPLICATE_ONE) => {
                if let Some(id) = self.rule_for(key, rules::DUPLICATE_ONE, settings) {
                    return self.duplicate(id, settings);
                }
            }
            _ => {}
        }
        Wish::Nothing
    }

    /// Opens the panel for the folder of a browser. `false` for the key of
    /// anything else.
    fn folder_pressed(&mut self, key: &Key, seen: &Seen) -> bool {
        if key.as_str() == ADD_SCRIPT
            && let LaunchScript::Missing(folder) | LaunchScript::Changed(folder) =
                &seen.launch_script
        {
            self.open = Some(Open::ChooseScript(folder.clone()));
            return true;
        }
        let folders = choice::folders_to_choose(&seen.browsers);
        let mut folders = folders.into_iter().enumerate();
        let Some((_, (names, folder))) = folders.find(|(at, _)| allow_folder(*at) == *key) else {
            return false;
        };
        let folder = folder.to_owned();
        self.open = Some(Open::ChooseProfiles { names, folder });
        true
    }

    /// Opens the arguments of a browser. `false` for the key of anything else.
    fn launch_pressed(&mut self, key: &Key, settings: &Settings, seen: &Seen) -> bool {
        let of_selected = match self.selected(SHOWN).as_slice() {
            [one] if key.as_str() == LAUNCH => listed(one, None, settings, seen),
            _ => None,
        };
        let Some(choice) = of_selected.or_else(|| listed(key, Some(LAUNCH), settings, seen)) else {
            return false;
        };
        let target = choice.place.target();
        let launch = settings.launch_of(&target).cloned().unwrap_or_default();
        self.open = Some(Open::Launch {
            needs_consent: launch.waits_for_consent(),
            name: choice.name,
            target,
            launch,
        });
        true
    }

    fn save_launch(&mut self, seen: &Seen) -> Wish {
        let Some(Open::Launch { target, launch, .. }) = self.open.take() else {
            return Wish::Nothing;
        };
        let (browsers, launch) = (seen.browsers.clone(), launch::finished(&launch));
        self::change(move |settings| choice::set_launch(settings, &browsers, &target, launch))
    }

    pub fn turn_to(&mut self, page: &str) -> Wish {
        let is_new = self.page.as_str() != page;
        self.page = page.into();
        self.refused.clear();
        if is_new && page == DIAGNOSTICS {
            Wish::Examine
        } else {
            Wish::Nothing
        }
    }

    fn add_host(&mut self, settings: &Settings) -> Wish {
        let Some(Open::Host { typed, problem }) = &mut self.open else {
            return Wish::Nothing;
        };
        let host = typed.trim().to_lowercase();
        if ShortHost::parse(&host).is_none() {
            *problem = Some(say!("expand-host-wrong"));
            return Wish::Nothing;
        }
        self.open = None;
        if settings.links.expand_hosts.contains(&host) {
            return Wish::Nothing;
        }
        self::change(move |settings| settings.links.expand_hosts.push(host))
    }

    fn typed(&mut self, key: &Key, text: &str, settings: &Settings, seen: &Seen) -> Wish {
        if key.as_str() == HOST {
            self.open = Some(Open::Host {
                typed: text.to_owned(),
                problem: None,
            });
            return Wish::Nothing;
        }
        if key.as_str() == launch::ARGUMENTS
            && let Some(Open::Launch {
                launch,
                needs_consent,
                ..
            }) = &mut self.open
        {
            launch::typed(launch, text, *needs_consent);
            return Wish::Nothing;
        }
        let Some(choice) = listed(key, Some("letter"), settings, seen) else {
            return Wish::Nothing;
        };
        let place = place::key(&choice.place);
        let target = choice.place.target();
        self.refused.retain(|(refused, ..)| *refused != place);
        match choice::read_letter(settings, &seen.browsers, &target, text) {
            Ok(letter) if letter == choice.letter => Wish::Nothing,
            Ok(letter) => {
                let browsers = seen.browsers.clone();
                self::change(move |settings| {
                    choice::set_letter(settings, &browsers, &target, letter);
                })
            }
            Err(problem) => {
                self.refused.push((place, text.to_owned(), problem));
                Wish::Nothing
            }
        }
    }
}

fn general(
    settings: &Settings,
    seen: &Seen,
    attempt: &Attempt,
    desktop: Desktop<'_>,
) -> Vec<Section> {
    let Desktop {
        platform,
        has_tray,
        no_notices,
        ..
    } = desktop;
    let mut rows = Vec::new();
    if is_built("settings.language", platform) {
        rows.push(language(settings));
    }
    if let Some(state) = seen.at_login {
        rows.push(start_at_login(state, platform));
    }
    if !has_tray {
        rows.push(
            Row::new(
                "no-tray",
                say!("icon-none"),
                super::shell::note(Tone::Plain, say!("icon-none-text"), Vec::new()),
            )
            .words(&say!("icon-none-search")),
        );
    } else if is_built("tray.icon-style", platform) {
        let label = match platform {
            Platform::Macos => say!("icon-macos"),
            Platform::Windows => say!("icon-windows"),
            Platform::Linux => say!("icon-linux"),
        };
        let styles = [
            TrayIcon::Outline,
            TrayIcon::Filled,
            TrayIcon::PrimaryBrowser,
        ];
        rows.push(
            Row::new(
                TRAY_STYLE,
                label,
                Control::Choice {
                    options: styles
                        .map(|style| Choice::new(style_key(style), style_name(style)))
                        .to_vec(),
                    chosen: Some(style_key(settings.tray.icon).into()),
                },
            )
            .words(&say!("icon-search")),
        );
    }
    if has_tray {
        rows.extend(toggles(GENERAL, settings, platform));
    }
    let mut default = registration::rows(seen, attempt, platform);
    if is_built("routing.default-lost", platform) {
        let warns = settings.default_browser.warn;
        let mut row = Row::new(WARN, say!("warn-default"), Control::Switch(warns))
            .help(say!("warn-default-help"))
            .words(&say!("warn-default-search"));
        row.problem = no_notices.filter(|_| warns).map(str::to_owned);
        default.push(row);
    }
    let mut sections = vec![Section::new(default), Section::new(rows)];
    if is_built("routing.notices", platform) {
        sections.push(link_notices(settings, no_notices, platform));
    }
    sections
}

fn language(settings: &Settings) -> Row {
    let offered = LANGUAGES.iter().map(|one| Choice::new(one.tag, one.name));
    let mut options = vec![Choice::new(SYSTEM, say!("language-system"))];
    options.extend(offered);
    let known = settings.language.as_deref().and_then(text::named);
    let tag = known.map_or(SYSTEM, |one| one.tag);
    Row::new(
        LANGUAGE,
        say!("language"),
        Control::Choice {
            options,
            chosen: Some(tag.into()),
        },
    )
    .words(&say!("language-search"))
}

fn link_notices(settings: &Settings, no_notices: Option<&str>, platform: Platform) -> Section {
    let level = settings.notices.links;
    let mut row = Row::new(
        LINK_NOTICES,
        say!("link-notices"),
        Control::Choice {
            options: LEVELS
                .map(|level| Choice::new(level_key(level), level_name(level)))
                .to_vec(),
            chosen: Some(level_key(level).into()),
        },
    )
    .help(say!("link-notices-help"))
    .words(&say!("link-notices-search"));
    row.problem = no_notices
        .filter(|_| level != Level::Never)
        .map(str::to_owned);
    let mut rows = vec![row];
    rows.extend(toggles(NOTICES, settings, platform));
    Section::new(rows)
}

/// Whether the user has just turned on something that the system shows as a
/// notice, and that it may ask about.
pub fn wants_notices(key: &Key, change: &Change) -> bool {
    match (key.as_str(), change) {
        (WARN, Change::Switched(on)) => *on,
        (LINK_NOTICES, Change::Chosen(level)) => level.as_str() != level_key(Level::Never),
        _ => false,
    }
}

pub fn start_at_login(state: AtLogin, platform: Platform) -> Row {
    let row = Row::new(
        START_AT_LOGIN,
        say!("login-start"),
        Control::Switch(state == AtLogin::On),
    )
    .words(&say!("login-start-search"));
    row.help(match (state, platform) {
        (AtLogin::Refused, Platform::Macos) => say!("login-refused-macos"),
        (AtLogin::Refused, Platform::Windows) => say!("login-refused-windows"),
        (AtLogin::Refused, Platform::Linux) => say!("login-refused-linux"),
        _ => say!("login-start-help"),
    })
}

fn picker(settings: &Settings, seen: &Seen, platform: Platform) -> Vec<Section> {
    let sizes = [IconSize::Small, IconSize::Medium, IconSize::Large];
    let mut rows = Vec::new();
    if is_built("picker.list-layout", platform) {
        let layouts = [Layout::Row, Layout::List];
        let layouts = layouts.map(|layout| Choice::new(layout_key(layout), layout_name(layout)));
        rows.push(
            Row::new(
                LAYOUT,
                say!("picker-layout"),
                Control::Choice {
                    options: layouts.to_vec(),
                    chosen: Some(layout_key(settings.picker.layout).into()),
                },
            )
            .words(&say!("picker-layout-search")),
        );
    }
    if is_built("picker.appearance", platform) {
        rows.push(Row::new(
            ICON_SIZE,
            say!("picker-size"),
            Control::Choice {
                options: sizes
                    .map(|size| Choice::new(size_key(size), size_name(size)))
                    .to_vec(),
                chosen: Some(size_key(settings.picker.icon_size).into()),
            },
        ));
    }
    rows.extend(toggles(PICKER, settings, platform));
    for row in &mut rows {
        // A list is nothing but names.
        if row.key.as_str() == NAMES {
            row.enabled = settings.picker.layout == Layout::Row;
        }
    }
    if seen.access.keys_unknown.is_some() {
        for row in &mut rows {
            if row.key.as_str() == FOR_EXTENSION {
                row.help = None;
            }
        }
    }
    vec![Section::new(rows)]
}

fn advanced(settings: &Settings, desktop: Desktop<'_>) -> Vec<Section> {
    let options = Section::new(toggles(ADVANCED, settings, desktop.platform));
    let mut several = Section::new(vec![folder::row(desktop.folder)]);
    managed::forbid(&mut several.rows, Permission::SettingsFolder, settings);
    let removal = Row::new(
        "removal",
        say!("removal"),
        Control::Buttons(vec![Button::new(GIVE_BACK, say!("give-back"))]),
    )
    .help(say!("give-back-help"))
    .words(&say!("give-back-search"));
    let data = Section::new(vec![
        Row::new(
            "data",
            say!("data"),
            Control::Buttons(vec![
                Button::new(DELETE_DATA, say!("delete-everything-ask"))
                    .role(ButtonRole::Destructive),
            ]),
        )
        .words(&say!("data-search")),
        Row::new(
            "support",
            say!("support"),
            Control::Buttons(vec![
                Button::new(REPORT, say!("report-show")),
                Button::new(FEEDBACK, say!("feedback")).look(ButtonLook::Link),
                Button::new(PRIVACY, say!("privacy")).look(ButtonLook::Link),
                Button::new(WELCOME, say!("show-welcome")).look(ButtonLook::Link),
            ]),
        )
        .help(say!("support-help"))
        .words(&say!("support-search")),
    ]);
    vec![options, several, Section::new(vec![removal]), data]
}

fn edit_rules(edit: impl FnOnce(&mut Vec<Rule>) + 'static) -> Wish {
    change(move |settings| edit(&mut settings.rules))
}

fn dialog(open: &Open, settings: &Settings, seen: &Seen, desktop: Desktop<'_>) -> Dialog {
    let platform = desktop.platform;
    let cancel = || Button::new(CANCEL, say!("cancel")).role(ButtonRole::Cancel);
    match open {
        Open::DeleteAll => Dialog::Alert(Alert {
            title: say!("delete-everything-title"),
            text: match desktop.folder {
                None => say!("delete-everything-text"),
                Some(folder) => say!(
                    "delete-everything-shared",
                    folder = folder.path.display().to_string()
                ),
            },
            tone: Tone::Warning,
            buttons: vec![
                Button::new(DELETE, say!("delete-everything")).role(ButtonRole::Destructive),
                cancel(),
            ],
        }),
        Open::GiveBack(names) => Dialog::Alert(Alert {
            title: say!("give-back-title"),
            text: gives_back(names, platform),
            tone: Tone::Info,
            buttons: vec![
                Button::new(GIVE, say!("give-back-now")).role(ButtonRole::Default),
                cancel(),
            ],
        }),
        Open::History(count) => Dialog::Alert(Alert {
            title: say!("clear-history-title", count = *count),
            text: say!("clear-history-text"),
            tone: Tone::Info,
            buttons: vec![
                Button::new(CLEAR_HISTORY, say!("clear-history-now")).role(ButtonRole::Destructive),
                Button::new(CANCEL, say!("clear-history-keep")).role(ButtonRole::Cancel),
            ],
        }),
        Open::AppFor(service) => Dialog::File(place::app_panel(
            APP_FILE,
            &say!("choose-app-for", service = service.name),
        )),
        Open::Host { typed, problem } => {
            let mut row = Row::new(
                HOST,
                say!("expand-host"),
                Control::Text(TextField {
                    text: typed.clone(),
                    example: "go.example.com".to_owned(),
                    kind: TextKind::Line,
                }),
            )
            .help(say!("expand-host-help"));
            row.problem.clone_from(problem);
            Dialog::Sheet(Sheet {
                title: say!("expand-host-title"),
                sections: vec![Section::new(vec![row])],
                buttons: vec![
                    cancel(),
                    Button::new(ADD, say!("add")).role(ButtonRole::Default),
                ],
            })
        }
        Open::Launch {
            name,
            launch,
            needs_consent,
            ..
        } => Dialog::Sheet(Sheet {
            title: say!("arguments-title", name = name),
            sections: vec![Section::new(launch::rows(
                launch,
                *needs_consent,
                launch::Whose::Several,
            ))],
            buttons: vec![
                cancel(),
                Button::new(SAVE_LAUNCH, say!("save")).role(ButtonRole::Default),
            ],
        }),
        Open::RemoveRules => {
            let own = settings.rules.iter().filter(|rule| !rule.managed);
            let count = own.count();
            Dialog::Alert(Alert {
                title: say!("remove-rules-title", count = count),
                text: say!("remove-rules-text"),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new(REMOVE_RULES, say!("remove-rules-now"))
                        .role(ButtonRole::Destructive),
                    cancel(),
                ],
            })
        }
        Open::Report(text) => {
            let text = Row::new(
                "report",
                say!("report"),
                Control::Value {
                    text: text.clone(),
                    tone: Tone::Plain,
                    code: true,
                },
            );
            let first = note(
                "report-note",
                say!("report-note"),
                Tone::Info,
                &say!("report-note-text"),
            );
            Dialog::Sheet(Sheet {
                title: say!("report-title"),
                sections: vec![Section::new(vec![first]), Section::new(vec![text])],
                buttons: vec![
                    Button::new(CANCEL, say!("close")).role(ButtonRole::Cancel),
                    Button::new(COPY_REPORT, say!("copy")).role(ButtonRole::Default),
                ],
            })
        }
        Open::ChooseFolder => Dialog::File(folder::panel()),
        Open::ChooseProfiles { names, folder } => Dialog::File(FileDialog {
            key: PROFILES_FOLDER.into(),
            title: say!("browsers-folder-title", browsers = names),
            accept: say!("browsers-folder-accept"),
            purpose: FileUse::Folder {
                start: Some(folder.clone()),
            },
            kinds: Vec::new(),
        }),
        Open::ChooseScript(folder) => Dialog::File(FileDialog {
            key: SCRIPT_FOLDER.into(),
            title: say!("launch-script-folder"),
            accept: say!("launch-script-save"),
            purpose: FileUse::Folder {
                start: Some(folder.clone()),
            },
            kinds: Vec::new(),
        }),
        Open::Folder(chosen) => chosen.alert(settings.rules.len(), cancel()),
        Open::ImportFile => Dialog::File(rules::import_panel()),
        Open::ExportFile => Dialog::File(rules::export_panel()),
        Open::Import(taken) => {
            Dialog::Sheet(rules::preview(taken, settings, seen, platform, cancel()))
        }
        Open::Mode(draft) => Dialog::Sheet(draft.sheet(settings, seen)),
        Open::DeleteModes(gone) => Dialog::Alert(gone.alert(settings)),
        Open::Failed { title, text } => failure(title.clone(), text),
    }
}

/// What happens to the links when Viareto gives them back.
fn gives_back(names: &[String], platform: Platform) -> String {
    let links = match (platform, names) {
        (Platform::Linux, []) => say!("give-back-linux-unknown"),
        (Platform::Macos, []) => say!("give-back-macos-unknown"),
        (Platform::Windows, []) => say!("give-back-windows-unknown"),
        (Platform::Linux, [one]) => say!("give-back-linux", browser = one),
        (Platform::Macos, [one]) => say!("give-back-macos", browser = one),
        (Platform::Windows, [one]) => say!("give-back-windows", browser = one),
        // One gets the links of http and the other one those of https.
        (Platform::Linux, [one, other, ..]) => {
            say!("give-back-linux-two", browser = one, other = other)
        }
        (Platform::Macos, [one, other, ..]) => {
            say!("give-back-macos-two", browser = one, other = other)
        }
        (Platform::Windows, [one, other, ..]) => {
            say!("give-back-windows-two", browser = one, other = other)
        }
    };
    [links, say!("give-back-then")].join(" ")
}

/// The title of an alert when the settings could not be written.
pub fn not_saved() -> String {
    say!("not-saved")
}

/// Says that something did not work.
pub fn failure(title: String, text: &str) -> Dialog {
    Dialog::Alert(Alert {
        title,
        text: text.to_owned(),
        tone: Tone::Error,
        buttons: vec![Button::new(CLOSE, say!("ok")).role(ButtonRole::Default)],
    })
}

/// The browsers of the list that this computer does not have, such as after
/// an import from another one.
fn missing(settings: &Settings, seen: &Seen) -> Option<Row> {
    let names: Vec<String> = choice::missing(settings, &seen.browsers)
        .into_iter()
        .map(|target| place::stored(target, seen).name)
        .collect();
    if names.is_empty() {
        return None;
    }
    let text = say!(
        "browsers-missing-text",
        browsers = names.join(&say!("list-comma"))
    );
    let control = super::shell::note(
        Tone::Plain,
        text,
        vec![Button::new(FORGET_MISSING, say!("browsers-missing-forget"))],
    );
    Some(Row::new("missing", say!("browsers-missing"), control))
}

/// The button for one of [`choice::folders_to_choose`].
fn allow_folder(at: usize) -> Key {
    Key::from(ALLOW_FOLDER).part(&at.to_string())
}

/// Says which browsers are without their profiles in the list, and why.
fn without_profiles(seen: &Seen, platform: Platform) -> Vec<Row> {
    let mut others = Vec::new();
    let mut safari = None;
    for browser in seen.browsers.iter().filter(|browser| {
        let has_row = matches!(
            browser.profiles_unknown,
            Some(ProfilesUnknown::NotPermitted | ProfilesUnknown::NotChosen)
        );
        browser.is_browser && !has_row && !choice::needs_script(browser, platform)
    }) {
        if let Some(row) = menu(browser, seen) {
            safari.get_or_insert(row);
        } else {
            others.push(browser);
        }
    }
    let mut rows = Vec::new();
    let folders = choice::folders_to_choose(&seen.browsers);
    if !folders.is_empty() {
        let folders = folders.into_iter().enumerate();
        let buttons = folders.map(|(at, (names, _))| {
            Button::new(
                allow_folder(at),
                say!("browsers-folder-allow", browsers = names),
            )
        });
        let text = say!("browsers-folder-how");
        rows.push(Row::new(
            "profiles-folders",
            say!("browsers-refused"),
            super::shell::note(Tone::Info, text, buttons.collect()),
        ));
    }
    if let Some(names) = choice::denied_profile_names(&seen.browsers, platform) {
        let (text, buttons) = if platform == Platform::Macos {
            (
                format!("{}\n{names}", say!("browsers-refused-how")),
                vec![Button::new(OPEN_PERMISSIONS, say!("files-and-folders"))],
            )
        } else {
            (say!("profiles-not-permitted", name = names), Vec::new())
        };
        rows.push(Row::new(
            "profiles-refused",
            say!("browsers-refused"),
            super::shell::note(Tone::Warning, text, buttons),
        ));
    }
    rows.extend(launch_script(seen, platform));
    rows.extend(safari);
    let text = choice::profile_notes(others.into_iter());
    if !text.is_empty() {
        rows.push(note(
            "no-profiles",
            say!("browsers-no-profiles"),
            Tone::Plain,
            &text,
        ));
    }
    rows
}

/// Says what a sandboxed edition can do with a script that the user adds, and
/// what that script gets.
fn launch_script(seen: &Seen, platform: Platform) -> Option<Row> {
    let add = |label| Button::new(ADD_SCRIPT, label);
    let show = || Button::new(SHOW_SCRIPT, say!("launch-script-show"));
    let (tone, text, buttons) = match &seen.launch_script {
        LaunchScript::NotNeeded => return None,
        LaunchScript::Missing(_) => {
            let browsers = seen.browsers.iter();
            let names: Vec<&str> = browsers
                .filter(|browser| choice::needs_script(browser, platform))
                .map(|browser| browser.name.as_str())
                .collect();
            if names.is_empty() {
                return None;
            }
            let text = say!(
                "launch-script-missing",
                browsers = names.join(&say!("list-comma"))
            );
            (Tone::Info, text, vec![add(say!("launch-script-add"))])
        }
        LaunchScript::Changed(_) => (
            Tone::Warning,
            say!("launch-script-changed"),
            vec![add(say!("launch-script-replace")), show()],
        ),
        LaunchScript::Ready(_) => (Tone::Success, say!("launch-script-ready"), vec![show()]),
    };
    let control = super::shell::note(tone, text, buttons);
    Some(Row::new("launch-script", say!("launch-script"), control))
}

/// Says how the profiles of a browser get into the list that has them only in
/// its menu, which is Safari.
fn menu(browser: &Browser, seen: &Seen) -> Option<Row> {
    let name = &browser.name;
    let page = match seen.titles {
        TitleAccess::Asks(page) => Some(page),
        TitleAccess::Open | TitleAccess::Never(_) => None,
    };
    let (tone, text, button) = match browser.profiles_unknown? {
        ProfilesUnknown::MenuUnused => {
            let text = match page {
                Some(page) => say!("browser-menu-asks", permission = page),
                None => say!("browser-menu-unused", browser = name),
            };
            let button = Button::new(USE_MENUS, say!("browser-menu-use", browser = name));
            (Tone::Info, text, button)
        }
        ProfilesUnknown::MenuNotPermitted => {
            let mut text = vec![say!("browser-menu-refused", browser = name)];
            text.extend(page.map(|page| say!("browser-menu-allow-in", permission = page)));
            let button = Button::new(USE_MENUS, say!("allow"));
            (Tone::Warning, text.join(" "), button)
        }
        ProfilesUnknown::MenuNotSeen => (
            Tone::Info,
            say!("browser-menu-unseen", browser = name),
            Button::new(USE_MENUS, say!("browser-menu-look")),
        ),
        ProfilesUnknown::NotPermitted
        | ProfilesUnknown::NotChosen
        | ProfilesUnknown::Unreadable => return None,
    };
    let control = super::shell::note(tone, text, vec![button]);
    let label = say!("browser-menu", name = name);
    Some(Row::new("menu-profiles", label, control))
}

/// Says how the containers of Firefox get into the list. Nearly every Firefox
/// has some that the user never made, so this is only for somebody who has
/// switched the extension on.
fn closed_containers(seen: &Seen, settings: &Settings) -> Option<Row> {
    let mut browsers = seen.browsers.iter();
    let closed = browsers.find(|browser| browser.closed_containers && settings.links.extension)?;
    let text = say!("containers-text", browser = &closed.name);
    Some(note("containers", say!("containers"), Tone::Plain, &text))
}

/// Says what the free mode of a store edition leaves out, and leads to the
/// offer.
fn free_mode(key: &str, text: String) -> Row {
    #[cfg(any(test, sells))]
    let buttons = vec![store::show_offer(key)];
    #[cfg(not(any(test, sells)))]
    let buttons = Vec::new();
    let text = super::shell::note(Tone::Plain, text, buttons);
    Row::new(key, say!("store-free"), text)
}

fn note(key: &str, label: String, tone: Tone, text: &str) -> Row {
    Row::new(
        key,
        label,
        super::shell::note(tone, text.to_owned(), Vec::new()),
    )
}

/// The option in the settings file that a row changes, apart from those of
/// services and shortcuts.
pub fn option_of(key: &str) -> Option<&'static str> {
    if let Some(toggle) = TOGGLES.iter().find(|toggle| toggle.key == key) {
        return Some(toggle.option);
    }
    Some(match key {
        PRIMARY => "primary",
        ALTERNATIVE => "alternative",
        ALTERNATIVE_KEY => "alternative_key",
        SHOWN => "browsers",
        LAYOUT => "picker.layout",
        ICON_SIZE => "picker.icon_size",
        LANGUAGE => "language",
        TRAY_STYLE => "tray.icon",
        WARN => "default_browser.warn",
        LINK_NOTICES => "notices.links",
        EXPAND_HOSTS => "links.expand_hosts",
        RUN_SCRIPT => "links.run_script",
        SCRIPT => "links.script",
        _ => return None,
    })
}

fn toggles(page: &str, settings: &Settings, platform: Platform) -> Vec<Row> {
    TOGGLES
        .iter()
        .filter(|toggle| toggle.page == page && is_built(toggle.feature, platform))
        .map(|toggle| {
            let row = Row::new(
                toggle.key,
                (toggle.label)(),
                Control::Switch((toggle.get)(settings)),
            )
            .words(&(toggle.words)());
            match toggle.help {
                Some(help) => row.help(help()),
                None => row,
            }
        })
        .collect()
}

/// The row for the primary browser. Without a choice of the user it shows the
/// browser that stands in.
pub fn primary(settings: &Settings, list: &[Listed], seen: &Seen) -> Row {
    let stands_in = place::primary(settings, settings.primary.as_ref(), &seen.browsers);
    let stands_in = stands_in.map(|choice| choice.place.target());
    // A destination that is gone is shown as such.
    let target = settings.primary.clone().or(stands_in);
    let label = say!("primary-browser");
    destination(PRIMARY, label, list, target.as_ref(), seen).words(&say!("primary-browser-search"))
}

/// A row that chooses a browser, a profile, a private window, the picker, or
/// a way to choose among several browsers.
fn destination(
    key: &str,
    label: String,
    list: &[Listed],
    target: Option<&Target>,
    seen: &Seen,
) -> Row {
    let (options, chosen) = several::choices(list, target, seen);
    let mut row = Row::new(key, label, Control::Choice { options, chosen });
    let several = target.filter(|target| target.several().is_some());
    row.problem = several.and_then(|target| place::stored(target, seen).problem);
    row
}

fn several_field<'a>(key: &'static str, target: &'a Target) -> several::Field<'a> {
    let is_primary = key == PRIMARY;
    several::Field {
        key,
        label: match is_primary {
            true => say!("primary-browsers"),
            false => say!("alternative-browsers"),
        },
        target,
        is_primary,
    }
}

fn alternative_key(settings: &Settings, platform: Platform) -> Row {
    let (keys, help): (&[HeldKey], String) = match platform {
        Platform::Macos => (&HeldKey::ALL, say!("alternative-keys-macos")),
        Platform::Windows | Platform::Linux => (
            &[
                HeldKey::Shift,
                HeldKey::Control,
                HeldKey::Alt,
                HeldKey::Meta,
            ],
            say!("alternative-keys"),
        ),
    };
    let chosen = settings.held_key(platform);
    let mut options: Vec<Choice> = keys
        .iter()
        .map(|&key| Choice::new(key.key(), key_name(key, platform)))
        .collect();
    if !keys.contains(&chosen) {
        // Settings from another platform.
        let mut foreign = Choice::new(chosen.key(), key_name(chosen, platform));
        foreign.enabled = false;
        options.push(foreign);
    }
    Row::new(
        ALTERNATIVE_KEY,
        say!("alternative-key"),
        Control::Choice {
            options,
            chosen: Some(chosen.key().into()),
        },
    )
    .help(help)
    .words(&say!("alternative-key-search"))
}

pub fn key_name(key: HeldKey, platform: Platform) -> String {
    match (key, platform) {
        (HeldKey::Fn, _) => say!("key-fn"),
        (HeldKey::Shift, _) => say!("key-shift"),
        (HeldKey::Control, Platform::Macos) => say!("key-control"),
        (HeldKey::Control, _) => say!("key-ctrl"),
        (HeldKey::Alt, Platform::Macos) => say!("key-option"),
        (HeldKey::Alt, _) => say!("key-alt"),
        (HeldKey::Meta, Platform::Macos) => say!("key-command"),
        (HeldKey::Meta, Platform::Windows) => say!("key-windows"),
        (HeldKey::Meta, Platform::Linux) => say!("key-super"),
    }
}

const LEVELS: [Level; 4] = [Level::Never, Level::Failures, Level::Rules, Level::Every];

const fn level_key(level: Level) -> &'static str {
    match level {
        Level::Never => "never",
        Level::Failures => "failures",
        Level::Rules => "rules",
        Level::Every => "every",
    }
}

fn level_name(level: Level) -> String {
    match level {
        Level::Never => say!("notices-never"),
        Level::Failures => say!("notices-failures"),
        Level::Rules => say!("notices-rules"),
        Level::Every => say!("notices-every"),
    }
}

const fn style_key(style: TrayIcon) -> &'static str {
    match style {
        TrayIcon::Outline => "outline",
        TrayIcon::Filled => "filled",
        TrayIcon::PrimaryBrowser => "primary-browser",
    }
}

fn style_name(style: TrayIcon) -> String {
    match style {
        TrayIcon::Outline => say!("icon-outline"),
        TrayIcon::Filled => say!("icon-filled"),
        TrayIcon::PrimaryBrowser => say!("icon-primary"),
    }
}

const fn layout_key(layout: Layout) -> &'static str {
    match layout {
        Layout::Row => "row",
        Layout::List => "list",
    }
}

fn layout_name(layout: Layout) -> String {
    match layout {
        Layout::Row => say!("picker-row"),
        Layout::List => say!("picker-list"),
    }
}

const fn size_key(size: IconSize) -> &'static str {
    match size {
        IconSize::Small => "small",
        IconSize::Medium => "medium",
        IconSize::Large => "large",
    }
}

fn size_name(size: IconSize) -> String {
    match size {
        IconSize::Small => say!("size-small"),
        IconSize::Medium => say!("size-medium"),
        IconSize::Large => say!("size-large"),
    }
}

fn host_key(index: usize) -> Key {
    Key::from(EXPAND_HOSTS).part(&index.to_string())
}

/// The line of a browser in the list of the shown ones.
fn line_key(listed: &Listed) -> Key {
    Key::from(SHOWN).part(&place::key(&listed.place))
}

/// The browser behind an item of the list, or behind a control in its line.
fn listed(key: &Key, part: Option<&str>, settings: &Settings, seen: &Seen) -> Option<Listed> {
    choice::all(settings, &seen.browsers)
        .into_iter()
        .find(|choice| {
            let item = line_key(choice);
            match part {
                Some(part) => *key == item.part(part),
                None => *key == item,
            }
        })
}

/// What the rows that the welcome window shares with the settings ask for.
pub fn shared(key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Wish {
    match change {
        Change::Pressed(_) if key.as_str() == BECOME_DEFAULT => Wish::BecomeDefault,
        Change::Pressed(_) => rules::setup(key, seen).unwrap_or(Wish::Nothing),
        Change::Switched(on) if key.as_str() == START_AT_LOGIN => Wish::StartAtLogin(*on),
        Change::Chosen(chosen) if key.as_str() == PRIMARY => {
            choose(PRIMARY, chosen, settings, seen)
        }
        _ => Wish::Nothing,
    }
}

fn switched(key: &Key, on: bool, settings: &Settings, seen: &Seen) -> Wish {
    if let Some(toggle) = TOGGLES.iter().find(|toggle| toggle.key == key.as_str()) {
        let set = toggle.set;
        return change(move |settings| set(settings, on));
    }
    let Some(choice) = listed(key, Some("on"), settings, seen) else {
        return Wish::Nothing;
    };
    let target = choice.place.target();
    let browsers = seen.browsers.clone();
    change(move |settings| choice::set_shown(settings, &browsers, &target, on))
}

fn choose(key: &str, chosen: &Key, settings: &Settings, seen: &Seen) -> Wish {
    let target = |old| {
        let list = seen.destinations(settings);
        several::chosen(&list, chosen, old, key == PRIMARY)
    };
    match key {
        PRIMARY => match target(settings.primary.as_ref()) {
            Some(target) => change(move |settings| settings.primary = Some(target)),
            None => Wish::Nothing,
        },
        ALTERNATIVE => match target(Some(&settings.alternative)) {
            Some(target) => change(move |settings| settings.alternative = target),
            None => Wish::Nothing,
        },
        ALTERNATIVE_KEY => match HeldKey::from_key(chosen.as_str()) {
            Some(key) => change(move |settings| settings.alternative_key = Some(key)),
            None => Wish::Nothing,
        },
        LANGUAGE if chosen.as_str() == SYSTEM => change(|settings| settings.language = None),
        LANGUAGE => text::named(chosen.as_str()).map_or(Wish::Nothing, |one| {
            change(move |settings| settings.language = Some(one.tag.to_owned()))
        }),
        TRAY_STYLE => [
            TrayIcon::Outline,
            TrayIcon::Filled,
            TrayIcon::PrimaryBrowser,
        ]
        .into_iter()
        .find(|style| style_key(*style) == chosen.as_str())
        .map_or(Wish::Nothing, |style| {
            change(move |settings| settings.tray.icon = style)
        }),
        LINK_NOTICES => LEVELS
            .into_iter()
            .find(|level| level_key(*level) == chosen.as_str())
            .map_or(Wish::Nothing, |level| {
                change(move |settings| settings.notices.links = level)
            }),
        LAYOUT => [Layout::Row, Layout::List]
            .into_iter()
            .find(|layout| layout_key(*layout) == chosen.as_str())
            .map_or(Wish::Nothing, |layout| {
                change(move |settings| settings.picker.layout = layout)
            }),
        ICON_SIZE => [IconSize::Small, IconSize::Medium, IconSize::Large]
            .into_iter()
            .find(|size| size_key(*size) == chosen.as_str())
            .map_or(Wish::Nothing, |size| {
                change(move |settings| settings.picker.icon_size = size)
            }),
        _ => Wish::Nothing,
    }
}

fn moved(item: &Key, before: Option<&Key>, settings: &Settings, seen: &Seen) -> Wish {
    let Some(choice) = listed(item, None, settings, seen) else {
        return Wish::Nothing;
    };
    let target = choice.place.target();
    let before = before
        .and_then(|before| listed(before, None, settings, seen))
        .map(|choice| choice.place.target());
    let browsers = seen.browsers.clone();
    change(move |settings| choice::move_before(settings, &browsers, &target, before.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::FakeCalendar;
    use viareto_core::ports::{Calendar as _, Utc};

    /// Settings without a row, each with the reason.
    pub const NOT_IN_THE_WINDOW: [(&str, &str); 1] =
        [("links.script", "the editor for scripts changes it")];

    #[test]
    fn every_row_belongs_to_a_record_of_the_ledger() {
        for feature in TOGGLES.iter().map(|toggle| toggle.feature).chain([
            "tray.icon-style",
            "picker.appearance",
            "apps.desktop-apps",
        ]) {
            assert!(
                viareto_core::catalog::FEATURES
                    .iter()
                    .chain(viareto_core::catalog::BEYOND)
                    .any(|record| record.key == feature),
                "{feature}"
            );
        }
    }

    #[test]
    fn the_primary_browser_says_when_a_focus_has_chosen_it() {
        use viareto_core::ports::Catalog as _;
        use viareto_core::ports::fake::FakeSystem;

        let seen = Seen {
            browsers: FakeSystem::with_browsers().browsers().unwrap(),
            ..Seen::default()
        };
        let calendar = FakeCalendar::default();
        let help = |settings: &Settings| {
            let window = Window::new(None);
            let moment = at(&calendar);
            let sections = window.browsers(settings, settings, &seen, Platform::Macos, moment);
            let mut rows = sections.into_iter().flat_map(|section| section.rows);
            let row = rows.find(|row| row.key == Key::from(PRIMARY)).unwrap();
            row.help.unwrap()
        };
        let mut settings = Settings {
            primary: Some(Target::browser("firefox")),
            ..Settings::default()
        };
        assert!(!help(&settings).contains("Focus"));
        settings.begin_focus(Some(Target::Prompt), None);
        assert!(help(&settings).ends_with("Until the Focus ends, that is the picker."));
        settings.end_focus();
        assert!(!help(&settings).contains("Focus"));
    }

    fn at(calendar: &FakeCalendar) -> Moment<'_> {
        Moment {
            at: calendar.now(),
            calendar,
            zone: &Utc,
        }
    }

    /// The names of all settings, with the objects opened up.
    fn names(value: &serde_json::Value, path: &str, found: &mut Vec<(String, String)>) {
        match value {
            // A destination is one setting, and so are the choices for the
            // services and the keys of a shortcut.
            serde_json::Value::Object(fields)
                if !["primary", "alternative", "apps"].contains(&path)
                    && !path.starts_with("shortcuts.") =>
            {
                for (name, value) in fields {
                    let path = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}.{name}")
                    };
                    names(value, &path, found);
                }
            }
            value => found.push((path.to_owned(), value.to_string())),
        }
    }

    fn all_settings(settings: &Settings) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut value = serde_json::to_value(settings).expect("settings are JSON");
        // System Default omits the field on disk. Count its row on both
        // sides of a change, just as for settings written as null.
        if value.get("language").is_none() {
            value["language"] = serde_json::Value::Null;
        }
        names(&value, "", &mut found);
        found
    }

    /// Something else than what the control shows.
    fn other_values(control: &Control) -> Vec<Change> {
        match control {
            Control::Switch(on) => vec![Change::Switched(!on)],
            Control::Choice { options, chosen } => options
                .iter()
                .filter(|option| Some(&option.key) != chosen.as_ref())
                // It opens a panel.
                .filter(|option| option.key.as_str() != place::CHOOSE_APP)
                .map(|option| Change::Chosen(option.key.clone()))
                .collect(),
            Control::Text(_) => vec![Change::Typed("q".to_owned())],
            Control::Items(items) => {
                let mut changes = Vec::new();
                if items.remove.is_some() && !items.items.is_empty() {
                    changes.push(Change::Removed(vec![items.items[0].key.clone()]));
                }
                if items.reorder.is_some() && items.items.len() > 1 {
                    changes.push(Change::Moved {
                        item: items.items[0].key.clone(),
                        before: None,
                    });
                }
                changes
            }
            Control::Shortcut(_) => vec![Change::Recorded(None)],
            _ => Vec::new(),
        }
    }

    #[test]
    fn every_setting_has_exactly_one_row() {
        use viareto_core::ports::Catalog as _;
        use viareto_core::ports::fake::FakeSystem;
        use viareto_core::shortcuts::Place;

        let keys = |place| {
            let held = [HeldKey::Control, HeldKey::Alt].into_iter().collect();
            Some(Shortcut::new(held, Place::find(place)?))
        };
        let has_window = |platform: &Platform| is_built("settings.window", *platform);
        for platform in Platform::ALL.into_iter().filter(has_window) {
            let settings = Settings {
                primary: Some(Target::browser("firefox")),
                alternative_key: Some(HeldKey::Shift),
                rules: ["a", "b"]
                    .map(|id| Rule::new(id, id, Target::Prompt))
                    .to_vec(),
                links: viareto_core::settings::Links {
                    expand_hosts: vec!["go.example".to_owned()],
                    ..Default::default()
                },
                apps: [("zoom".to_owned(), Use::Off)].into(),
                shortcuts: viareto_core::settings::Shortcuts {
                    menu: keys("KeyM"),
                    open_copied: keys("KeyO"),
                    open_copied_alternative: keys("KeyP"),
                    ..Default::default()
                },
                ..Settings::default()
            };
            let seen = Seen {
                browsers: FakeSystem::with_browsers().browsers().unwrap(),
                ..Seen::default()
            };
            let mut window = Window::new(None);
            let (Content::Form(form), None) = window.describe(
                &settings,
                &seen,
                &Attempt::None,
                &Shortcuts::default(),
                Desktop {
                    platform,
                    has_tray: true,
                    no_notices: None,
                    folder: None,
                },
                at(&FakeCalendar::default()),
            ) else {
                panic!("the settings are a form");
            };
            let before = all_settings(&settings);
            let mut rows: Vec<(String, String)> = Vec::new();
            let all = form
                .pages
                .iter()
                .flat_map(|page| &page.sections)
                .flat_map(|section| &section.rows);
            for row in all {
                let inner: Vec<&Row> = match &row.control {
                    Control::Items(items) => {
                        items.items.iter().flat_map(|item| &item.rows).collect()
                    }
                    _ => Vec::new(),
                };
                for part in std::iter::once(row).chain(inner) {
                    for change in other_values(&part.control) {
                        let Wish::Change(edit) = window.used(&part.key, &change, &settings, &seen)
                        else {
                            panic!("{} does nothing with {change:?}", part.key);
                        };
                        let mut changed = settings.clone();
                        edit(&mut changed);
                        let after = all_settings(&changed);
                        assert_eq!(before.len(), after.len(), "{}", part.key);
                        for (old, new) in before.iter().zip(&after) {
                            if old != new {
                                // The organization locks the right row.
                                let option = managed::option_of(&row.key).unwrap_or_default();
                                assert!(
                                    option == old.0
                                        || option.starts_with("apps.") && old.0 == "apps"
                                        || old.0 == "rules",
                                    "{} is no row for {}",
                                    row.key,
                                    old.0
                                );
                                // Each service has a row of its own.
                                let row = match services::find(&row.key) {
                                    Some(_) => APPS.to_owned(),
                                    None => row.key.to_string(),
                                };
                                rows.push((old.0.clone(), row));
                            }
                        }
                    }
                }
            }
            rows.sort();
            rows.dedup();
            let mut missing: Vec<&str> = Vec::new();
            for (setting, _) in &before {
                let of: Vec<&str> = rows
                    .iter()
                    .filter(|(name, _)| name == setting)
                    .map(|(_, row)| row.as_str())
                    .collect();
                match of.as_slice() {
                    [] => missing.push(setting),
                    [_] => {}
                    several => panic!("{setting} has several rows: {several:?}"),
                }
            }
            missing.sort_unstable();
            // What is not built on the platform has no row either.
            let mut expected = NOT_IN_THE_WINDOW.map(|(name, _)| name).to_vec();
            for toggle in TOGGLES {
                if !is_built(toggle.feature, platform) {
                    let mut changed = settings.clone();
                    (toggle.set)(&mut changed, !(toggle.get)(&settings));
                    let after = all_settings(&changed);
                    let pairs = before.iter().zip(&after);
                    expected.extend(pairs.filter(|(a, b)| a != b).map(|(old, _)| &*old.0));
                }
            }
            if !is_built("settings.shortcuts", platform) {
                let names = before.iter().map(|(name, _)| name.as_str());
                expected.extend(names.filter(|name| name.starts_with("shortcuts.")));
            }
            expected.sort_unstable();
            assert_eq!(missing, expected, "{}", platform.name());
        }
    }
}
