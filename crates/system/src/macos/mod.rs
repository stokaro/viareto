//! macOS: Launch Services for the list of apps, `open` for starting them.

#[cfg(feature = "mac-app-sandbox")]
mod access;
mod ffi;
mod login;
mod pasteboard;
#[cfg(feature = "mac-app-sandbox")]
mod script;
pub(crate) mod shortcut;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use objc2_core_graphics::CGEventFlags;
use plist::{Dictionary, Value};
use viareto_core::automation::{Context, DEADLINE};
use viareto_core::browsers::{self, Known, OWN_IDS, WEB_APP, WEB_APP_PAGE};
use viareto_core::feature::Platform;
use viareto_core::link::{Link, OWN_SCHEME};
use viareto_core::managed::POLICIES;
use viareto_core::ports::{
    App, Automations, Availability, Calendar, Catalog, DataAccess, DefaultBrowser, HeldKeys,
    LaunchScript, Launcher, NextStep, NotOpened, PickerPlace, Place, PortError, Record, Registered,
    Registration, Session, SourceApps, Store as _, TitleAccess, WindowTitles,
};
use viareto_core::request::{Confidence, Key, Keys, Source, SourceApp};
use viareto_core::target::{
    AppId, AutomationTarget, Browser, OpenOptions, ProfileId, ProfilesUnknown, Workspaces,
};
use viareto_core::{say, word};

use crate::automation;
use crate::containers;
use crate::found::{self, Found};
use crate::fronts::Fronts;
use crate::patience::Patience;
use crate::role::{Poll, RoleChanges};
use crate::safari::{self, Goal, Note, Part};
use crate::store::FileStore;
use crate::{web_app, workspaces};

#[cfg(feature = "mac-app-sandbox")]
pub(crate) use ffi::bookmarks;
use ffi::element::Element;
pub(super) use ffi::integer;
pub use ffi::languages;
pub use login::LoginItem;
pub use pasteboard::copies;

/// Any https link: Launch Services only looks at the scheme.
const WEB_LINK: &str = "https://example.com/";

/// macOS 27 lists individual browsers under Viareto in Files & Folders.
/// Slack from the App Store has a separate container. Its old link stops at
/// the parent page on macOS 27.3.
fn permission_page(access: DataAccess) -> &'static str {
    match access {
        DataAccess::BrowserProfiles => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"
        }
        DataAccess::SlackWorkspaces => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        }
    }
}

/// A property list has a few kinds of values more than JSON. No policy has one
/// of them.
fn as_json(value: Value) -> Result<serde_json::Value, String> {
    Ok(match value {
        Value::Array(values) => values
            .into_iter()
            .map(as_json)
            .collect::<Result<Vec<_>, _>>()?
            .into(),
        Value::Dictionary(fields) => {
            let fields = fields.into_iter();
            let fields = fields.map(|(name, value)| Ok((name, as_json(value)?)));
            serde_json::Value::Object(fields.collect::<Result<_, String>>()?)
        }
        Value::Boolean(value) => value.into(),
        Value::Integer(value) => value.as_signed().ok_or(word!("mac-large-value"))?.into(),
        Value::Real(value) => value.into(),
        Value::String(value) => value.into(),
        _ => return Err(say!("mac-not-value")),
    })
}

/// Where macOS keeps what the profiles have set. Only the system writes there.
const MANAGED: &str = "/Library/Managed Preferences";

/// What a configuration profile has set for the application. The command-line
/// program asks for the same ones.
///
/// The interface for preferences remembers its first answer: a program that
/// runs already would not see a new profile. So the files come first, and the
/// interface stands in for a file that cannot be read.
pub fn policies() -> Result<serde_json::Map<String, serde_json::Value>, PortError> {
    let user = std::env::var_os("USER").filter(|user| !user.is_empty());
    let user = user.or_else(|| Some(std::env::home_dir()?.file_name()?.to_owned()));
    policies_in(Path::new(MANAGED), user.as_deref())
}

fn policies_in(
    folder: &Path,
    user: Option<&OsStr>,
) -> Result<serde_json::Map<String, serde_json::Value>, PortError> {
    let name = format!("{}.plist", OWN_IDS[0]);
    // As in the search of the system, a value for the user comes before the
    // same one for the computer.
    let of_user = user.map(|user| folder.join(user).join(&name));
    let mut policies = serde_json::Map::new();
    for path in of_user.into_iter().chain([folder.join(&name)]) {
        let content = match std::fs::read(&path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return forced(),
        };
        let failed =
            |why: &dyn std::fmt::Display| PortError::new(crate::explain(path.display(), why));
        let value = Value::from_reader(std::io::Cursor::new(content));
        let Value::Dictionary(fields) = value.map_err(|error| failed(&error))? else {
            return Err(failed(&word!("mac-no-dictionary")));
        };
        // The profile has fields of its own, such as `PayloadUUID`.
        let is_ours = |name: &String| !name.starts_with("Payload");
        for (name, value) in fields.into_iter().filter(|(name, _)| is_ours(name)) {
            let value = as_json(value).map_err(|why| failed(&crate::explain(&name, why)))?;
            policies.entry(name).or_insert(value);
        }
    }
    Ok(policies)
}

/// The same from the interface for preferences.
fn forced() -> Result<serde_json::Map<String, serde_json::Value>, PortError> {
    let mut policies = serde_json::Map::new();
    for policy in &POLICIES {
        let Some(content) = ffi::forced_preference(policy.name, OWN_IDS[0]) else {
            continue;
        };
        let value = Value::from_reader(std::io::Cursor::new(content))
            .map_err(|error| error.to_string())
            .and_then(as_json)
            .map_err(|why| PortError::new(crate::explain(policy.name, why)))?;
        policies.insert(policy.name.to_owned(), value);
    }
    Ok(policies)
}

/// The name and the version of the system.
pub fn version() -> Option<String> {
    let path = "/System/Library/CoreServices/SystemVersion.plist";
    let fields = Value::from_file(path).ok()?.into_dictionary()?;
    let read = |name: &str| fields.get(name)?.as_string();
    Some(format!(
        "{} {}",
        read("ProductName")?,
        read("ProductVersion")?
    ))
}

/// The page of the system's settings where the user allows an ordinary app to
/// use the accessibility interface. From 27.3 on, the page "Accessibility" is
/// for assistive apps only.
fn control_page(version: &str) -> &'static str {
    let number = version.rsplit(' ').next().unwrap_or_default();
    let mut parts = number.split('.').map(|part| part.parse().unwrap_or(0));
    match (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) {
        (0..=26, _) => word!("mac-accessibility"),
        (27, 0..=2) => word!("mac-device-control"),
        (_, _) => word!("mac-protection"),
    }
}

/// Restrictions of the signed variant, also used when inspecting bundles.
const SANDBOXED: bool = cfg!(feature = "mac-app-sandbox");

/// The services of this Mac.
#[derive(Clone, Debug)]
pub struct System {
    /// The App Sandbox drops the arguments a program passes to another.
    sandboxed: bool,
}

impl Default for System {
    fn default() -> System {
        System {
            sandboxed: SANDBOXED,
        }
    }
}

/// Reads what an app says about itself. `None` when it is not a bundle with
/// an identifier.
fn describe(bundle: &Path) -> Option<Found> {
    let info = Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    from_info(info.as_dictionary()?, bundle)
}

fn app_from(bundle: &Path) -> Option<App> {
    let info = Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let found = from_info(info, bundle)?;
    Some(App {
        workspaces: workspaces_of(&found.id, bundle),
        is_web_app: is_web_app(info, &found.id),
        id: found.id,
        name: found.name,
        path: found.path,
    })
}

/// The workspaces of Slack. The edition of the App Store has its data in a
/// container. macOS asks the user before a program looks into one of another
/// app, and a click on a link is no moment for that question. So Viareto looks
/// there only with Full Disk Access.
fn workspaces_of(id: &AppId, bundle: &Path) -> Workspaces {
    if id.as_str() != "com.tinyspeck.slackmacgap" {
        return Workspaces::None;
    }
    // A grant of Full Disk Access does not give our sandbox access to Slack.
    if SANDBOXED {
        return Workspaces::Unknown(ProfilesUnknown::Unreadable);
    }
    let Some(home) = std::env::home_dir() else {
        return Workspaces::None;
    };
    let is_from_store = bundle.join("Contents/_MASReceipt/receipt").exists();
    let below = if is_from_store {
        if !has_full_disk_access() {
            return Workspaces::Unknown(ProfilesUnknown::NotPermitted);
        }
        "Library/Containers/com.tinyspeck.slackmacgap/Data/Library/Application Support/Slack"
    } else {
        "Library/Application Support/Slack"
    };
    workspaces::newest(std::iter::once(home.join(below)))
}

/// Without the permission macOS refuses this file and asks nothing.
fn has_full_disk_access() -> bool {
    std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok()
}

/// Chromium writes the address of the page into the app, and Safari gives it
/// an identifier below its own.
fn is_web_app(info: &Dictionary, id: &AppId) -> bool {
    info.contains_key("CrAppModeShortcutURL") || id.as_str().starts_with("com.apple.Safari.WebApp.")
}

fn text<'a>(info: &'a Dictionary, key: &str) -> Option<&'a str> {
    let text = info.get(key).and_then(Value::as_string)?.trim();
    (!text.is_empty()).then_some(text)
}

/// An app that a relative of Chromium made from a page. It starts its browser
/// and tells it to show the first page, whatever link it got. The browser
/// itself takes the link.
#[derive(Clone, Debug, Eq, PartialEq)]
struct WebApp {
    /// What the browser calls the app.
    id: String,
    browser: String,
    /// The folder with the profiles of the browser.
    data: PathBuf,
    /// The first page of the app.
    page: Link,
}

impl WebApp {
    fn at(bundle: &Path) -> Option<WebApp> {
        let info = Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
        let info = info.as_dictionary()?;
        // It ends with the profile, "Web Applications" and the app.
        let folder = Path::new(text(info, "CrAppModeUserDataDir")?);
        Some(WebApp {
            id: text(info, "CrAppModeShortcutID")?.to_owned(),
            browser: text(info, "CrBundleIdentifier")?.to_owned(),
            data: folder.ancestors().nth(3)?.to_owned(),
            page: Link::parse(text(info, "CrAppModeShortcutURL")?).ok()?,
        })
    }

    /// In a profile without the app the browser would open nothing.
    fn profile(&self) -> Result<ProfileId, PortError> {
        let file = self.data.join("Local State");
        let state = std::fs::read(&file)
            .map_err(|error| PortError::new(crate::explain(file.display(), error)))?;
        browsers::profile_of_web_app(&state, &self.id)
            .ok_or_else(|| PortError::new(say!("mac-no-app-profile")))
    }

    fn arguments(&self, profile: &ProfileId, link: &Link) -> Result<Vec<String>, PortError> {
        web_app::takes(&self.page, link)?;
        Ok(vec![
            format!("--profile-directory={profile}"),
            format!("{WEB_APP}{}", self.id),
            format!("{WEB_APP_PAGE}{link}"),
        ])
    }

    fn open(&self, system: &System, links: &[Link], background: bool) -> Result<(), NotOpened> {
        // This needs both the browser's Local State and launch arguments.
        if !system.passes_arguments() {
            return Err(PortError::new(word!("mac-sandbox-arguments")).into());
        }
        let browser = ffi::apps_with_id(&self.browser).into_iter().next();
        let browser = browser.ok_or_else(|| PortError::new(say!("mac-no-app-browser")))?;
        let profile = self.profile()?;
        for (opened, link) in links.iter().enumerate() {
            self.arguments(&profile, link)
                .and_then(|arguments| start(&browser, &[], Some(arguments), background))
                .map_err(|error| NotOpened { opened, error })?;
        }
        Ok(())
    }
}

fn from_info(info: &Dictionary, bundle: &Path) -> Option<Found> {
    let text = |key: &str| text(info, key);
    let name = text("CFBundleDisplayName")
        .or_else(|| text("CFBundleName"))
        .map(str::to_owned)
        .or_else(|| Some(bundle.file_stem()?.to_string_lossy().into_owned()))?;
    Some(Found {
        id: AppId::new(text("CFBundleIdentifier")?),
        name,
        path: bundle.to_path_buf(),
        program: Some(bundle.to_path_buf()),
        is_browser: opens_html(info) && takes_handoff(info),
        declares_shortcuts: shortcut::declared(info),
    })
}

fn strings<'a>(entry: &'a Dictionary, key: &str) -> impl Iterator<Item = &'a str> {
    entry
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_string)
}

/// A terminal registers for web links and sometimes for HTML files, and a
/// chat app for pages handed off from another device. Only browsers do both.
fn opens_html(info: &Dictionary) -> bool {
    info.get("CFBundleDocumentTypes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .any(|kind| {
            strings(kind, "LSItemContentTypes").any(|id| id == "public.html")
                || strings(kind, "CFBundleTypeExtensions")
                    .any(|extension| extension.eq_ignore_ascii_case("html"))
        })
}

fn takes_handoff(info: &Dictionary) -> bool {
    strings(info, "NSUserActivityTypes").any(|kind| kind == "NSUserActivityTypeBrowsingWeb")
}

/// The home folder of the user. In the sandbox `HOME` is the container, which
/// is `~/Library/Containers/ID/Data`.
fn home_of_user(home: &Path) -> &Path {
    let mut above = home.ancestors();
    let containers = above.find(|folder| folder.ends_with("Library/Containers"));
    let of_user = containers.and_then(|folder| folder.ancestors().nth(2));
    of_user.unwrap_or(home)
}

/// Opens the folders that the user has chosen for this edition.
#[cfg(feature = "mac-app-sandbox")]
fn open_folders() {
    if let Ok(store) = FileStore::standard() {
        access::open(&store);
    }
}

#[cfg(not(feature = "mac-app-sandbox"))]
fn open_folders() {}

/// Whether the user has chosen this folder already.
#[cfg(feature = "mac-app-sandbox")]
fn is_chosen(folder: &Path) -> bool {
    access::is_open(folder)
}

#[cfg(not(feature = "mac-app-sandbox"))]
fn is_chosen(_: &Path) -> bool {
    false
}

/// The script that passes arguments on for this edition. A test can ask for the
/// limits of the sandbox in a build without it, and there is none then.
#[cfg(feature = "mac-app-sandbox")]
fn script_state() -> LaunchScript {
    let home = std::env::home_dir();
    home.map_or(LaunchScript::NotNeeded, |home| {
        script::look(script::folder(home_of_user(&home)))
    })
}

#[cfg(not(feature = "mac-app-sandbox"))]
fn script_state() -> LaunchScript {
    LaunchScript::NotNeeded
}

fn has_script() -> bool {
    matches!(script_state(), LaunchScript::Ready(_))
}

/// How long the script may take. `open` waits when macOS asks the user about an
/// app that starts for the first time.
#[cfg(feature = "mac-app-sandbox")]
const SCRIPT_LIMIT: Duration = Duration::from_secs(60);

/// Hands the arguments of `open` to the script of the user.
#[cfg(feature = "mac-app-sandbox")]
fn open_with_script(arguments: &[String]) -> Result<(), PortError> {
    // Somebody can have changed it since the list of browsers was made.
    let LaunchScript::Ready(folder) = script_state() else {
        return Err(PortError::new(word!("mac-sandbox-arguments")));
    };
    match ffi::script::run(&script::file(&folder), arguments, SCRIPT_LIMIT) {
        // The browser can have the link by now, or get it when the user has
        // answered macOS. Another try would open it twice.
        Ok(ffi::script::Ended::Well | ffi::script::Ended::NotYet) => Ok(()),
        Err(error) => Err(PortError::new(say!("mac-script-failed", error = error))),
    }
}

#[cfg(not(feature = "mac-app-sandbox"))]
fn open_with_script(_: &[String]) -> Result<(), PortError> {
    Err(PortError::new(word!("mac-sandbox-arguments")))
}

/// Whether a file can say which profile of the browser gets these links.
/// Another browser, or this one with another link, would lose it and tell
/// nobody.
fn takes_profile_file(browser: &Browser, links: &[Link]) -> bool {
    let info = Value::from_file(browser.path.join("Contents/Info.plist")).ok();
    let info = info.as_ref().and_then(Value::as_dictionary);
    let known = browsers::known(&browser.id, &browser.path, Platform::Macos);
    info.is_some_and(shortcut::declared)
        && known.is_some_and(Known::takes_profile_file)
        && links.iter().all(Link::is_web)
}

/// Opens links in a profile with [such files](takes_profile_file). The browser
/// has nothing before the system takes them, so the router can still choose
/// another place.
fn open_in_profile(
    browser: &Browser,
    profile: &ProfileId,
    links: &[Link],
    background: bool,
) -> Result<(), PortError> {
    let links: Vec<&str> = links.iter().map(Link::as_str).collect();
    let files = shortcut::write(&shortcut::folder(), profile, &links)?;
    let mut open = Vec::new();
    if background {
        open.push("-g".to_owned());
    }
    open.push("-a".to_owned());
    open.push(browser.path.display().to_string());
    open.extend(files.iter().map(|file| file.display().to_string()));
    let starts = starts_of(&browser.path);
    let _turn = starts.lock().unwrap_or_else(PoisonError::into_inner);
    let result = run_open(&open);
    shortcut::sweep_later();
    result
}

impl System {
    /// Whether a browser gets the arguments that Viareto has for it.
    fn passes_arguments(&self) -> bool {
        !self.sandboxed || has_script()
    }

    fn find(&self, id: &AppId) -> Option<Found> {
        ffi::apps_with_id(id.as_str())
            .iter()
            .find_map(|bundle| describe(bundle))
    }
}

impl Catalog for System {
    fn browsers(&self) -> Result<Vec<Browser>, PortError> {
        let found: Vec<Found> = ffi::apps_for(WEB_LINK)
            .iter()
            .filter_map(|bundle| describe(bundle))
            .map(|found| {
                // Of two copies, the one the system starts for the identifier.
                let preferred = ffi::apps_with_id(found.id.as_str()).into_iter().next();
                match preferred {
                    Some(path) if path != found.path => describe(&path).unwrap_or(found),
                    _ => found,
                }
            })
            .collect();
        let home = std::env::home_dir();
        let home = home.as_deref().map(|home| match self.sandboxed {
            true => home_of_user(home),
            false => home,
        });
        let support = home.map(|home| home.join("Library/Application Support"));
        if self.sandboxed {
            shortcut::sweep_old();
            open_folders();
        }
        let data = |_: &Found, known: &Known| {
            known
                .data(Platform::Macos)
                .iter()
                .filter_map(|folder| Some(support.as_ref()?.join(folder).into()))
                .collect()
        };
        let can_pass_arguments = self.passes_arguments();
        let mut browsers = found::list(found, Platform::Macos, can_pass_arguments, &data);
        for browser in &mut browsers {
            if self.sandboxed
                && browser.profiles_unknown == Some(ProfilesUnknown::NotPermitted)
                && !browser.data.as_deref().is_some_and(is_chosen)
            {
                browser.profiles_unknown = Some(ProfilesUnknown::NotChosen);
            }
            // The preview of Safari has profiles of its own.
            if browser.id.as_str() == SAFARI && !self.sandboxed {
                safari::complete(browser, note().as_ref(), ffi::element::is_allowed);
            }
        }
        Ok(browsers)
    }

    fn app(&self, id: &AppId) -> Option<App> {
        ffi::apps_with_id(id.as_str())
            .iter()
            .find_map(|bundle| app_from(bundle))
    }

    fn app_at(&self, path: &Path) -> Option<App> {
        app_from(path)
    }

    fn open_permissions(&self, access: DataAccess) -> Result<(), PortError> {
        // A browser can still be off in Files & Folders after the user has
        // chosen its folder.
        if self.sandboxed && access != DataAccess::BrowserProfiles {
            return Err(PortError::new(word!("mac-sandbox-access")));
        }
        run_open(&[permission_page(access).to_owned()])
    }

    #[cfg(feature = "mac-app-sandbox")]
    fn allow_folder(&self, wanted: &Path, chosen: &Path) -> Result<(), PortError> {
        access::allow(&FileStore::standard()?, wanted, chosen)
    }

    fn launch_script(&self) -> LaunchScript {
        script_state()
    }

    #[cfg(feature = "mac-app-sandbox")]
    fn add_launch_script(&self, chosen: &Path) -> Result<(), PortError> {
        let home = std::env::home_dir()
            .ok_or_else(|| PortError::new(say!("system-missing-variable", name = "HOME")))?;
        script::save(&script::folder(home_of_user(&home)), chosen)
    }

    #[cfg(feature = "mac-app-sandbox")]
    fn show_launch_script(&self) -> Result<(), PortError> {
        match script_state() {
            LaunchScript::Ready(folder) | LaunchScript::Changed(folder) => {
                run_open(&["-R".to_owned(), script::file(&folder).display().to_string()])
            }
            LaunchScript::Missing(_) | LaunchScript::NotNeeded => Ok(()),
        }
    }

    fn use_menus(&self) -> Result<(), PortError> {
        if self.sandboxed {
            return Err(PortError::new(say!("mac-no-menu")));
        }
        if note().is_none() {
            keep(&Note::default())?;
        }
        if ffi::element::is_allowed() {
            self.look_into_menus();
        } else {
            ffi::element::ask();
        }
        Ok(())
    }

    fn look_into_menus(&self) {
        if self.sandboxed {
            return;
        }
        let Some(before) = note() else { return };
        if !ffi::element::is_allowed() {
            return;
        }
        let bundle = ffi::apps_with_id(SAFARI).into_iter().next();
        let app = bundle.and_then(|bundle| process_of(&bundle));
        let now = app.and_then(|process| safari::look(&Element::app(process, SAFARI_PATIENCE)));
        if let Some(now) = now.filter(|now| *now != before) {
            // The old names stay, and the next look tries again.
            let _ = keep(&now);
        }
    }

    fn apps_for(&self, scheme: &str) -> Vec<App> {
        let mut apps: Vec<App> = Vec::new();
        let first = ffi::default_app(scheme).and_then(|id| self.app(&AppId::new(id)));
        let others = ffi::apps_for(&format!("{scheme}:"));
        for app in first
            .into_iter()
            .chain(others.iter().filter_map(|bundle| app_from(bundle)))
        {
            if !apps.iter().any(|listed| listed.id == app.id) {
                apps.push(app);
            }
        }
        apps
    }
}

/// A link brings its sender with it here, and the shell reads it.
impl SourceApps for System {
    fn source(&self, _process: Option<u32>) -> Source {
        Source::Unknown(say!("mac-no-source"))
    }

    fn source_at(&self, path: &Path) -> Option<App> {
        self.app_at(path)
    }
}

const SAFARI: &str = "com.apple.Safari";

/// How long Safari may take for one answer, in seconds. It opens a window in
/// that time.
const SAFARI_PATIENCE: f32 = 2.0;

/// How long Safari may take until it runs.
const SAFARI_START: Duration = Duration::from_secs(10);

impl Part for Element {
    fn text(&self, attribute: &str) -> Option<String> {
        Element::text(self, attribute)
    }

    fn is(&self, attribute: &str) -> bool {
        Element::is(self, attribute)
    }

    fn parts(&self, attribute: &str) -> Vec<Element> {
        Element::parts(self, attribute)
    }

    fn set(&self, attribute: &str, on: bool) -> bool {
        Element::set(self, attribute, on)
    }

    fn act(&self, action: &str) -> bool {
        Element::act(self, action)
    }
}

/// What Viareto knows about the profiles of Safari. Without it the user does
/// not want them.
fn note() -> Option<Note> {
    let content = FileStore::standard().ok()?.read(Record::Safari).ok()??;
    // Whoever has damaged the file has not taken the wish back.
    Some(serde_json::from_slice(&content).unwrap_or_default())
}

fn keep(note: &Note) -> Result<(), PortError> {
    let content = serde_json::to_vec_pretty(note).map_err(|why| PortError::new(why.to_string()))?;
    FileStore::standard()?.replace(Record::Safari, &content)
}

fn process_of(bundle: &Path) -> Option<i32> {
    let processes = processes()?;
    let mut own = of_app(bundle, &processes);
    own.next().map(|process| process.id)
}

/// The private windows that Viareto has opened itself, by their identities.
static PRIVATE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// See [`safari::leave_private`].
fn leave_private_window(bundle: &Path) {
    let private = PRIVATE.lock().unwrap_or_else(PoisonError::into_inner);
    if private.is_empty() || !ffi::element::is_allowed() {
        return;
    }
    if let Some(process) = process_of(bundle) {
        let app = Element::app(process, SAFARI_PATIENCE);
        safari::leave_private(&app, &private, &safari::LIMITS);
    }
}

/// Opens links in a profile or a private window of Safari: brings a window of
/// it to the front of the others, and hands the links over as always.
fn open_in_safari(
    bundle: &Path,
    goal: Goal<'_>,
    links: &[Link],
    background: bool,
) -> Result<(), PortError> {
    if !ffi::element::is_allowed() {
        return Err(PortError::new(say!("mac-menu-denied")));
    }
    // Another link for Safari must not come between the window and this one.
    let starts = starts_of(bundle);
    let _turn = starts.lock().unwrap_or_else(PoisonError::into_inner);
    let mut process = process_of(bundle);
    let is_new = process.is_none();
    if is_new {
        start_now(bundle, &[], None, background)?;
        process = safari::until(SAFARI_START, || process_of(bundle));
    }
    let process = process.ok_or_else(|| PortError::new(say!("mac-launch-failed")))?;
    let app = Element::app(process, SAFARI_PATIENCE);
    let mut private = PRIVATE.lock().unwrap_or_else(PoisonError::into_inner);
    safari::bring(&app, goal, is_new, &mut private, &safari::LIMITS).map_err(PortError::new)?;
    start_now(bundle, links, None, background)
}

/// The title in the window of the app that the link came from. macOS makes
/// Viareto the active app before it hands the link over, so the window in
/// front says nothing.
impl WindowTitles for System {
    fn title(&self, source: &Source) -> Availability<String> {
        if self.sandboxed {
            return Availability::unavailable(word!("mac-sandbox-titles"));
        }
        let Source::Known(app) = source else {
            return Availability::unavailable(word!("system-unknown-source"));
        };
        if !ffi::element::is_allowed() {
            return Availability::unavailable(word!("mac-no-title-access"));
        }
        let Some(processes) = processes() else {
            return Availability::unavailable(word!("system-no-processes"));
        };
        let bundles = ffi::apps_with_id(app.id.as_str());
        let mut own = bundles.iter().flat_map(|bundle| of_app(bundle, &processes));
        own.find_map(|process| ffi::element::title(process.id))
            .map_or(
                // From macOS 27.3 on, the user can allow it for some apps.
                Availability::unavailable(word!("mac-no-title")),
                Availability::Available,
            )
    }

    fn access(&self) -> TitleAccess {
        if self.sandboxed {
            TitleAccess::Never(word!("mac-sandbox-titles"))
        } else if ffi::element::is_allowed() {
            TitleAccess::Open
        } else {
            TitleAccess::Asks(control_page(&version().unwrap_or_default()))
        }
    }

    fn ask_for_access(&self) -> Result<(), PortError> {
        if self.sandboxed {
            return Err(PortError::new(word!("mac-sandbox-titles")));
        }
        ffi::element::ask();
        Ok(())
    }
}

impl System {
    /// The app that has started this program.
    pub fn parent_app(&self) -> Source {
        let id = i32::try_from(std::os::unix::process::parent_id()).ok();
        let processes = processes().unwrap_or_default();
        let parent = processes.iter().find(|process| Some(process.id) == id);
        let bundles = parent
            .into_iter()
            .flat_map(|process| process.program.ancestors());
        let is_app = |path: &&Path| path.extension().is_some_and(|name| name == "app");
        let app = bundles
            .filter(is_app)
            .last()
            .and_then(|path| self.app_at(path));
        match app {
            Some(app) => Source::Known(SourceApp {
                id: app.id,
                name: app.name,
                confidence: Confidence::Certain,
            }),
            None => Source::Unknown(say!("mac-no-app")),
        }
    }
}

/// A program that runs.
#[derive(Debug, Eq, PartialEq)]
struct Process {
    id: i32,
    program: PathBuf,
}

fn processes() -> Option<Vec<Process>> {
    let result = Command::new("/bin/ps")
        .args(["-axo", "pid=,stat=,comm="])
        .output();
    let list = result.ok()?.stdout;
    Some(running_programs(&String::from_utf8_lossy(&list)))
}

/// Reads the list of `ps`. An app that the user opens for the first time is
/// stopped until they have answered the question of the system. It does not
/// run yet, and maybe never will.
fn running_programs(list: &str) -> Vec<Process> {
    let read = |line: &str| {
        let (id, line) = line.trim_start().split_once(' ')?;
        let (state, program) = line.trim_start().split_once(' ')?;
        (!state.starts_with('T')).then_some(Process {
            id: id.parse().ok()?,
            program: PathBuf::from(program.trim_start()),
        })
    };
    list.lines().filter_map(read).collect()
}

/// The lock that the starts of one app take.
fn starts_of(bundle: &Path) -> Arc<Mutex<()>> {
    static STARTS: Mutex<BTreeMap<PathBuf, Arc<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    let mut starts = STARTS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(starts.entry(bundle.to_owned()).or_default())
}

/// The processes of an app, without the helpers that lie elsewhere in it.
fn of_app<'a>(bundle: &Path, processes: &'a [Process]) -> impl Iterator<Item = &'a Process> {
    let programs = bundle.join("Contents/MacOS");
    let is_own = move |process: &&Process| process.program.starts_with(&programs);
    processes.iter().filter(is_own)
}

/// What the browser has to get as its arguments, for each start. `None` when it
/// needs only the links, which the system hands over as events.
fn program_arguments(
    place: &Place,
    links: &[Link],
    options: &OpenOptions,
) -> Option<Vec<Vec<String>>> {
    let launches = browsers::launches(place, links, options, Platform::Macos);
    let only_links = launches.iter().flatten().eq(links.iter().map(Link::as_str));
    (!only_links).then_some(launches)
}

/// The arguments of `open`. A link starts with its scheme, so `open` cannot
/// take it for an option.
fn open_arguments(
    bundle: &Path,
    links: &[Link],
    arguments: Option<Vec<String>>,
    background: bool,
) -> Vec<String> {
    let mut open = Vec::new();
    if background {
        open.push("-g".to_owned());
    }
    if arguments.is_some() {
        // The app may have started since anybody looked, and then its
        // arguments would be lost.
        open.push("-n".to_owned());
    }
    open.push("-a".to_owned());
    open.push(bundle.display().to_string());
    match arguments {
        Some(arguments) => {
            open.push("--args".to_owned());
            open.extend(arguments);
        }
        None => open.extend(links.iter().map(escaped)),
    }
    open
}

/// The link in the form that `open` passes on as it is.
///
/// `open` escapes what an address may not contain. On macOS 15 it then escapes
/// the percent signs too, so `%20` beside a `|` arrives as `%2520`, which is
/// another address. macOS 27 leaves the escapes alone. This does what macOS 27
/// does, and there is nothing left for `open` to change.
fn escaped(link: &Link) -> String {
    let text = link.as_str();
    let colon = text.find(':').map_or(0, |at| at + 1);
    let start = if text[colon..].starts_with("//") {
        colon + 2
    } else {
        colon
    };
    let end = if start == colon {
        colon
    } else {
        let end = text[start..].find(['/', '\\', '?', '#']);
        end.map_or(text.len(), |end| start + end)
    };
    let mut out = text[..start].to_owned();
    let (user, host) = match text[start..end].rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, &text[start..end]),
    };
    if let Some(user) = user {
        escape(user, &mut out);
        out.push('@');
    }
    match link.host() {
        Some(ascii) if !host.is_ascii() => {
            out.push_str(ascii);
            let port = host.rsplit_once(':').map(|(_, port)| port);
            if let Some(port) = port.filter(|port| port.bytes().all(|b| b.is_ascii_digit())) {
                out.push(':');
                out.push_str(port);
            }
        }
        _ => out.push_str(host),
    }
    let mut rest = &text[end..];
    // A browser reads it as a slash there.
    if let Some(path) = rest.strip_prefix('\\') {
        out.push('/');
        rest = path;
    }
    match rest.split_once('#') {
        Some((before, fragment)) => {
            escape(before, &mut out);
            out.push('#');
            escape(&fragment.replace('#', "%23"), &mut out);
        }
        None => escape(rest, &mut out),
    }
    out
}

/// Escapes the characters that no part of an address may contain, and a
/// percent sign that starts no escape.
fn escape(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let is_digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
    for (at, &byte) in bytes.iter().enumerate() {
        let is_free = match byte {
            b'%' => is_digit(at + 1) && is_digit(at + 2),
            b'"' | b'<' | b'>' | b'[' | b']' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}' => false,
            _ => byte.is_ascii_graphic(),
        };
        if is_free {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
}

fn run_open(arguments: &[String]) -> Result<(), PortError> {
    let result = Command::new("/usr/bin/open")
        .args(arguments)
        // `open` takes a link for a path when such a path exists below the
        // current folder.
        .current_dir("/")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| PortError::new(crate::explain("/usr/bin/open", error)))?;
    if result.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&result.stderr);
    let line = message.lines().find(|line| !line.trim().is_empty());
    Err(PortError::new(match line {
        Some(line) => line.trim().to_owned(),
        None => say!("mac-open-ended", status = result.status.to_string()),
    }))
}

impl System {
    fn shortcuts(&self) -> Result<Command, PortError> {
        if let Some(why) = self.unavailable() {
            return Err(PortError::new(why));
        }
        let mut command = Command::new("/usr/bin/shortcuts");
        command.current_dir("/").stdin(Stdio::null());
        Ok(command)
    }
}

/// The first answer of the service behind it takes some seconds.
const LIST_LIMIT: Duration = Duration::from_secs(20);

impl Automations for System {
    fn unavailable(&self) -> Option<&'static str> {
        self.sandboxed.then(|| word!("mac-no-shortcuts"))
    }

    fn run(&self, automation: &AutomationTarget, context: &Context) -> Result<(), PortError> {
        let mut command = self.shortcuts()?;
        automation::run(context, DEADLINE, |file| {
            command.args(["run", "--input-path", file, "--", &automation.run]);
            Ok(command)
        })
    }

    fn list(&self) -> Availability<Vec<String>> {
        let output = self.shortcuts().and_then(|mut command| {
            command.arg("list");
            automation::output(command, LIST_LIMIT)
        });
        let output = match output {
            Ok(output) => output,
            Err(error) => return Availability::Unavailable(error.to_string().into()),
        };
        let mut names: Vec<String> = String::from_utf8_lossy(&output)
            .lines()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        Availability::Available(names)
    }
}

impl Launcher for System {
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened> {
        // A stored destination can outlive the browser list it came from.
        // Fail before delivery so the router can make one fallback choice.
        if self.sandboxed
            && (!place.is_any_window()
                || options.new_window
                || options.app_window
                || !options.arguments.is_empty())
        {
            if let Place::Browser {
                browser,
                profile: Some(profile),
            } = place
                && !options.new_window
                && !options.app_window
                && options.arguments.is_empty()
                && takes_profile_file(browser, links)
            {
                return Ok(open_in_profile(
                    browser,
                    profile,
                    links,
                    options.background,
                )?);
            }
            if !has_script() {
                return Err(PortError::new(word!("mac-sandbox-arguments")).into());
            }
        }
        if let Some((container, around)) = place.in_container() {
            return containers::open(self, container, &around, links, options);
        }
        let bundle: PathBuf = match place {
            Place::Browser { browser, .. } | Place::Private { browser } => browser.path.clone(),
            Place::App { app, .. } => match self.find(&app.id) {
                Some(found) => found.path,
                None => {
                    return Err(
                        PortError::new(say!("system-not-installed", name = &app.name)).into(),
                    );
                }
            },
        };
        if !bundle.exists() {
            return Err(PortError::new(say!(
                "system-not-found",
                path = bundle.display().to_string()
            ))
            .into());
        }
        if let Some(goal) = Goal::of(place) {
            return open_in_safari(&bundle, goal, links, options.background).map_err(|error| {
                // Maybe the profile is gone. Then the settings say so.
                self.look_into_menus();
                error.into()
            });
        }
        if let Place::App { .. } = place
            && !links.is_empty()
            && links.iter().all(Link::is_web)
            && let Some(app) = WebApp::at(&bundle)
        {
            return app.open(self, links, options.background);
        }
        // A browser that runs would open another window for its arguments.
        let is_there = links.is_empty() && place.is_any_window() && runs(&bundle);
        let launches = program_arguments(place, links, options).filter(|_| !is_there);
        let Some(launches) = launches else {
            return Ok(start(&bundle, links, None, options.background)?);
        };
        for (opened, arguments) in launches.into_iter().enumerate() {
            start(&bundle, links, Some(arguments), options.background)
                .map_err(|error| NotOpened { opened, error })?;
        }
        Ok(())
    }

    fn open_with_handler(&self, link: &Link) -> Result<(), PortError> {
        run_open(&[link.to_string()])
    }
}

fn runs(bundle: &Path) -> bool {
    processes().is_some_and(|list| of_app(bundle, &list).next().is_some())
}

/// Starts an app with links or with arguments.
fn start(
    bundle: &Path,
    links: &[Link],
    arguments: Option<Vec<String>>,
    background: bool,
) -> Result<(), PortError> {
    // When an app starts for the first time, the system may ask the user.
    // It asks once, and a second start that waits for the same answer
    // never ends after a refusal. So each app starts once at a time.
    let starts = starts_of(bundle);
    let _turn = starts.lock().unwrap_or_else(PoisonError::into_inner);
    if !links.is_empty() && bundle.ends_with("Safari.app") {
        leave_private_window(bundle);
    }
    start_now(bundle, links, arguments, background)
}

/// The same for somebody who has the turn already.
fn start_now(
    bundle: &Path,
    links: &[Link],
    arguments: Option<Vec<String>>,
    background: bool,
) -> Result<(), PortError> {
    // The arguments of a program that runs already are lost. A second one
    // hands them to the first and ends. After `open -n` the Dock keeps an
    // icon for each of them. The other way hides a refusal of the user to
    // open an app for the first time, so it is only for one that runs.
    if let Some(arguments) = &arguments
        && runs(bundle)
    {
        return ffi::launch::another_instance(bundle, arguments, background)
            .map_err(PortError::new);
    }
    let has_arguments = arguments.is_some();
    let open = open_arguments(bundle, links, arguments, background);
    if has_arguments && SANDBOXED {
        return open_with_script(&open);
    }
    run_open(&open)
}

/// The registration on macOS. Only the application itself can ask for it,
/// because the system shows its question in the name of the bundle.
#[derive(Clone, Debug)]
pub struct Registrar;

impl Registrar {
    pub fn new(_: PathBuf) -> Registrar {
        Registrar
    }
}

impl Registration for Registrar {
    fn status(&self) -> Result<Availability<DefaultBrowser>, PortError> {
        Ok(Availability::Available(System::default().default_browser()))
    }

    fn registered(&self) -> Result<Availability<Registered>, PortError> {
        let bundles = ffi::apps_for(WEB_LINK);
        let mut apps = bundles.iter().filter_map(|bundle| describe(bundle));
        let is_listed = apps.any(|app| browsers::is_own(&app.id));
        Ok(Availability::Available(if is_listed {
            Registered::Yes
        } else {
            Registered::No
        }))
    }

    fn takes_own_links(&self) -> Result<Availability<bool>, PortError> {
        let app = ffi::default_app(OWN_SCHEME).map(AppId::new);
        Ok(Availability::Available(
            app.is_some_and(|app| browsers::is_own(&app)),
        ))
    }

    fn request(&self) -> Result<NextStep, PortError> {
        Err(PortError::new(say!("mac-default-ask")))
    }

    fn remove(&self, _: &DefaultBrowser) -> Result<(), PortError> {
        Err(PortError::new(say!("mac-default-remove")))
    }
}

impl System {
    /// Which app opens web links now.
    pub fn default_browser(&self) -> DefaultBrowser {
        DefaultBrowser {
            http: ffi::default_app("http").map(AppId::new),
            https: ffi::default_app("https").map(AppId::new),
        }
    }
}

/// How often Viareto looks who the default browser is. macOS has no
/// notification for it.
const LOOK: Duration = Duration::from_secs(5);

/// Tells when somebody may have changed the default browser.
pub fn role_changes() -> Result<Box<dyn RoleChanges>, PortError> {
    let look = || System::default().default_browser();
    Ok(Box::new(Poll::new(LOOK, look)))
}

fn keys(flags: CGEventFlags, is_fn_down: bool) -> Keys {
    [
        (CGEventFlags::MaskSecondaryFn, Key::Fn),
        (CGEventFlags::MaskShift, Key::Shift),
        (CGEventFlags::MaskControl, Key::Control),
        (CGEventFlags::MaskAlternate, Key::Alt),
        (CGEventFlags::MaskCommand, Key::Meta),
    ]
    .into_iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .map(|(_, key)| key)
    .chain(is_fn_down.then_some(Key::Fn))
    .collect()
}

/// How long a link waits for the keys. The window server answers within a few
/// milliseconds, or something is wrong with it.
const KEYS_LIMIT: Duration = Duration::from_millis(500);

impl HeldKeys for System {
    fn held(&self) -> Availability<Keys> {
        // The call has been seen to wait forever for a lock of the system.
        // A link must open all the same.
        static KEYBOARD: Patience = Patience::new();
        KEYBOARD
            .ask(KEYS_LIMIT, || keys(ffi::held_flags(), ffi::is_fn_down()))
            .map_or_else(
                || Availability::unavailable(word!("mac-no-keys")),
                Availability::Available,
            )
    }
}

/// Compare local dates, including the days that have 23 or 25 hours.
fn relative_day(at: SystemTime, now: SystemTime) -> Option<String> {
    let date = jiff::ZonedDateTime::try_from(at).ok()?.date();
    let today = jiff::ZonedDateTime::try_from(now).ok()?.date();
    if date == today {
        Some(say!("day-today"))
    } else if date == today.yesterday().ok()? {
        Some(say!("day-yesterday"))
    } else {
        None
    }
}

impl Calendar for System {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn day(&self, at: SystemTime) -> String {
        relative_day(at, self.now())
            .or_else(|| ffi::day(at))
            .unwrap_or_default()
    }

    fn time(&self, at: SystemTime, with_seconds: bool) -> String {
        ffi::time(at, with_seconds).unwrap_or_default()
    }
}

/// The picker is a panel at the pointer. A program without a window session, as
/// over SSH, cannot tell.
pub fn picker_place() -> Availability<PickerPlace> {
    match System::default().is_locked() {
        Availability::Available(_) => Availability::Available(PickerPlace::AtPointer),
        Availability::Unavailable(why) => Availability::Unavailable(why),
    }
}

impl Session for System {
    fn is_locked(&self) -> Availability<bool> {
        ffi::is_screen_locked().map_or(
            Availability::unavailable(word!("mac-no-session")),
            Availability::Available,
        )
    }

    /// An app goes on running after its last window has closed, and then the
    /// user has no browser open. The system cannot tell every such app: since
    /// macOS 26 a closed window can stay in its list.
    fn running(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        let Some(mut processes) = processes() else {
            return Availability::unavailable(word!("system-no-processes"));
        };
        if let Some(mut windows) = ffi::windows::all() {
            windows.retain(ffi::windows::Window::is_of_user);
            processes.retain(|process| windows.iter().any(|one| one.owner == process.id));
        }
        let runs = |id: &AppId| {
            let bundles = ffi::apps_with_id(id.as_str());
            let mut own = bundles.iter().flat_map(|bundle| of_app(bundle, &processes));
            own.next().is_some()
        };
        Availability::Available(apps.iter().filter(|id| runs(id)).cloned().collect())
    }

    fn last_used(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        match FRONTS.get() {
            Availability::Available(mut seen) => {
                seen.retain(|id| apps.contains(id));
                Availability::Available(seen)
            }
            Availability::Unavailable(why) => Availability::Unavailable(why),
        }
    }

    fn focus_session(&self) -> Availability<bool> {
        // The filter of a Focus says it instead, see `docs/automation.md`.
        Availability::unavailable(word!("mac-no-focus"))
    }
}

static FRONTS: Fronts<AppId> = Fronts::new();

/// Remembers from now on which app is in front. The class of the system that
/// tells it is in AppKit, so the shell passes it on, see [`came_forward`].
pub fn watch_front() {
    FRONTS.begin();
}

/// This app has come to the front.
pub fn came_forward(id: &str) {
    FRONTS.note(AppId::new(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::browser;
    use viareto_core::target::{Family, ProfileId};

    #[test]
    fn the_build_chooses_the_sandbox() {
        let system = System::default();
        assert_eq!(system.sandboxed, cfg!(feature = "mac-app-sandbox"));
        if system.sandboxed {
            assert!(system.shortcuts().is_err());
            assert!(system.use_menus().is_err());
        }
    }

    #[test]
    fn browser_profiles_open_files_and_folders() {
        let page = permission_page(DataAccess::BrowserProfiles);
        assert!(page.ends_with("?Privacy_FilesAndFolders"), "{page}");
        assert_ne!(page, permission_page(DataAccess::SlackWorkspaces));
    }

    #[test]
    fn the_permission_has_the_name_of_this_macos() {
        for (version, page) in [
            ("macOS 12.7.6", "Accessibility"),
            ("macOS 26.7.3", "Accessibility"),
            ("macOS 27.0.1", "Device Control and Data Access"),
            ("macOS 27.2.1", "Device Control and Data Access"),
            ("macOS 27.3", "System & App Protection Override"),
            ("macOS 28.0", "System & App Protection Override"),
            // Nobody knows the version.
            ("", "Accessibility"),
        ] {
            assert_eq!(control_page(version), page, "{version}");
        }
        assert!(version().is_some_and(|version| version.starts_with("macOS ")));
    }

    fn info(body: &str) -> Dictionary {
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>{body}</dict></plist>"
        );
        Value::from_reader_xml(text.as_bytes())
            .unwrap()
            .into_dictionary()
            .unwrap()
    }

    const HTML: &str = "<key>CFBundleDocumentTypes</key><array><dict>\
        <key>LSItemContentTypes</key><array><string>public.html</string></array></dict></array>";
    const HTML_BY_EXTENSION: &str = "<key>CFBundleDocumentTypes</key><array><dict>\
        <key>CFBundleTypeExtensions</key><array><string>HTML</string></array></dict></array>";
    const HANDOFF: &str = "<key>NSUserActivityTypes</key><array>\
        <string>NSUserActivityTypeBrowsingWeb</string></array>";
    const ID: &str = "<key>CFBundleIdentifier</key><string>com.example.app</string>";

    #[test]
    fn a_profile_has_the_format_of_the_settings() {
        let profile = br#"<?xml version="1.0" encoding="UTF-8"?>
            <plist version="1.0"><dict>
                <key>Organization</key><string>Example Corp</string>
                <key>AllowScripts</key><false/>
                <key>Rules</key><array><dict>
                    <key>name</key><string>Intranet</string>
                    <key>matchers</key><array><dict>
                        <key>type</key><string>domain</string>
                        <key>values</key><array><string>corp.example</string></array>
                    </dict></array>
                    <key>target</key><dict><key>type</key><string>prompt</string></dict>
                </dict></array>
            </dict></plist>"#;
        let value = Value::from_reader(std::io::Cursor::new(profile)).unwrap();
        let policies = as_json(value).unwrap().to_string();
        let managed = viareto_core::managed::Managed::parse(policies.as_bytes()).unwrap();
        assert_eq!(managed.organization(), "Example Corp");
        assert_eq!((managed.rules().len(), managed.locked()), (1, 1));
        assert!(as_json(Value::Data(vec![1])).is_err());
    }

    #[test]
    fn the_files_of_the_system_are_read_each_time() {
        let folder = tempfile::tempdir().unwrap();
        let write = |place: &Path, name: &str, fields: &str| {
            std::fs::create_dir_all(place).unwrap();
            let content = format!("<plist version=\"1.0\"><dict>{fields}</dict></plist>");
            std::fs::write(place.join(name), content).unwrap();
        };
        let look = || policies_in(folder.path(), Some(OsStr::new("me")));
        assert!(look().unwrap().is_empty());
        let own = format!("{}.plist", OWN_IDS[0]);
        let of_computer = "<key>PayloadUUID</key><string>1</string><key>Organization</key>\
                           <string>Computer</string><key>AllowScripts</key><false/>";
        write(folder.path(), &own, of_computer);
        write(
            folder.path(),
            "com.example.other.plist",
            "<key>A</key><true/>",
        );
        let of_user = "<key>Organization</key><string>User</string>";
        write(&folder.path().join("me"), &own, of_user);
        let expected = serde_json::json!({ "Organization": "User", "AllowScripts": false });
        assert_eq!(serde_json::Value::Object(look().unwrap()), expected);
        write(folder.path(), &own, "<key>Rules</key>");
        assert!(look().is_err());
    }

    #[test]
    fn what_the_user_has_written_is_no_policy() {
        let application = format!("com.example.viareto-policy-{}", std::process::id());
        let defaults = |arguments: &[&str]| {
            let status = Command::new("/usr/bin/defaults").args(arguments).status();
            assert!(status.unwrap().success());
        };
        defaults(&["write", &application, "Organization", "Mine"]);
        assert_eq!(ffi::forced_preference("Organization", &application), None);
        defaults(&["delete", &application]);
    }

    #[test]
    fn a_browser_declares_html_files_and_handoff() {
        let is_browser = |body: &str| {
            from_info(
                &info(&format!("{ID}{body}")),
                Path::new("/Applications/X.app"),
            )
            .unwrap()
            .is_browser
        };
        assert!(is_browser(&format!("{HTML}{HANDOFF}")));
        assert!(is_browser(&format!("{HTML_BY_EXTENSION}{HANDOFF}")));
        assert!(!is_browser(HTML), "a terminal");
        assert!(!is_browser(HANDOFF), "a chat app");
        assert!(!is_browser(""));
    }

    #[test]
    fn an_app_made_from_a_page_is_recognized() {
        let id = "<key>CFBundleIdentifier</key>";
        for (body, expected) in [
            (format!("{id}<string>com.example.app</string>"), false),
            (format!("{id}<string>com.apple.Safari</string>"), false),
            (
                format!("{id}<string>com.apple.Safari.WebApp.0A1B</string>"),
                true,
            ),
            (
                format!(
                    "{id}<string>com.google.Chrome.app.abc</string>\
                     <key>CrAppModeShortcutURL</key><string>https://example.com/</string>"
                ),
                true,
            ),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let bundle = folder.path().join("Page.app");
            std::fs::create_dir_all(bundle.join("Contents")).unwrap();
            let content = format!("<plist version=\"1.0\"><dict>{body}</dict></plist>");
            std::fs::write(bundle.join("Contents/Info.plist"), content).unwrap();
            let app = System::default().app_at(&bundle).unwrap();
            assert_eq!(app.is_web_app, expected, "{body}");
            assert_eq!(app.name, "Page");
            assert_eq!(app.path, bundle);
        }
        assert_eq!(System::default().app_at(Path::new("/etc/hosts")), None);
    }

    #[test]
    fn a_web_app_of_chromium_names_its_browser_and_the_data() {
        let folder = tempfile::tempdir().unwrap();
        let bundle = folder.path().join("Page.app");
        std::fs::create_dir_all(bundle.join("Contents")).unwrap();
        let read = |body: &str| {
            let content = format!("<plist version=\"1.0\"><dict>{ID}{body}</dict></plist>");
            std::fs::write(bundle.join("Contents/Info.plist"), content).unwrap();
            WebApp::at(&bundle)
        };
        let of = "<key>CrBundleIdentifier</key><string>com.google.Chrome</string>";
        let name = "<key>CrAppModeShortcutID</key><string>abc</string>";
        let data = "<key>CrAppModeUserDataDir</key>\
            <string>/data/Google/Chrome/-/Web Applications/_crx_abc</string>";
        let page = "<key>CrAppModeShortcutURL</key><string>https://chat.example/app/</string>";
        let app = read(&format!("{of}{name}{data}{page}")).unwrap();
        let expected = WebApp {
            id: "abc".to_owned(),
            browser: "com.google.Chrome".to_owned(),
            data: "/data/Google/Chrome".into(),
            page: Link::parse("https://chat.example/app/").unwrap(),
        };
        assert_eq!(app, expected);
        let sandbox = System { sandboxed: true };
        let request = Link::parse("https://chat.example/app/a").unwrap();
        let error = app.open(&sandbox, &[request], false).unwrap_err();
        assert_eq!(error.opened, 0);
        assert!(error.error.0.contains("App Sandbox"), "{error:?}");
        let arguments = |link: &str| {
            let link = Link::parse(link).unwrap();
            app.arguments(&ProfileId::new("Default"), &link)
        };
        let outside = arguments("https://chat.example/other?a=b").unwrap();
        assert_eq!(
            outside[2],
            "--app-launch-url-for-shortcuts-menu-item=https://chat.example/other?a=b"
        );
        for elsewhere in ["http://chat.example/app/", "https://www.chat.example/app/"] {
            let error = arguments(elsewhere).unwrap_err();
            assert_eq!(error.0, "it opens only pages of https://chat.example");
        }
        // One of Safari takes its links itself.
        assert_eq!(read(&format!("{of}{name}{page}")), None);
        assert_eq!(read(""), None);
    }

    #[test]
    fn a_bundle_is_named_by_its_display_name_first() {
        let read = |body: &str| from_info(&info(body), Path::new("/Applications/On Disk.app"));
        let name = |body: &str| read(&format!("{ID}{body}")).unwrap().name;
        assert_eq!(
            name(
                "<key>CFBundleDisplayName</key><string>Shown</string><key>CFBundleName</key><string>Short</string>"
            ),
            "Shown"
        );
        assert_eq!(
            name(
                "<key>CFBundleDisplayName</key><string> </string><key>CFBundleName</key><string>Short</string>"
            ),
            "Short"
        );
        assert_eq!(name(""), "On Disk");
        assert_eq!(
            read("<key>CFBundleName</key><string>No identifier</string>"),
            None
        );
    }

    #[test]
    fn links_go_as_events_and_options_as_arguments_of_a_second_start() {
        let link = Link::parse("https://a.example/?q=\"x y\"&z='$(id)'").unwrap();
        let bundle = Path::new("/Applications/C D.app");
        let place = |profile: Option<&str>| Place::Browser {
            browser: browser("com.google.Chrome", "Chrome", Family::Chromium),
            profile: profile.map(ProfileId::new),
        };
        let links = [link.clone()];
        let plain = OpenOptions::default();
        let behind = OpenOptions {
            background: true,
            ..OpenOptions::default()
        };
        let open = |place: &Place, links: &[Link], options: &OpenOptions| {
            let arguments = program_arguments(place, links, options);
            let arguments = arguments.map(|mut starts| {
                assert_eq!(starts.len(), 1);
                starts.remove(0)
            });
            open_arguments(bundle, links, arguments, options.background)
        };
        assert_eq!(
            open(&place(None), &links, &plain),
            [
                "-a",
                "/Applications/C D.app",
                "https://a.example/?q=%22x%20y%22&z='$(id)'"
            ]
        );
        assert_eq!(
            open(&place(None), &[], &behind),
            ["-g", "-a", "/Applications/C D.app"]
        );
        assert_eq!(
            open(&place(Some("Profile 1")), &links, &behind),
            [
                "-g",
                "-n",
                "-a",
                "/Applications/C D.app",
                "--args",
                "--profile-directory=Profile 1",
                link.as_str()
            ]
        );
    }

    /// The right side is what `open` of macOS 27.3 makes of the left one.
    #[test]
    fn a_link_for_open_has_only_what_an_address_may_have() {
        for (link, wanted) in [
            ("https://a.example/one%20two?x=%2F", None),
            ("https://a.example/one%20two?q='a'(b)*!$,;:@&=+~#a%23", None),
            ("https://[::1]:8080/one%20two?a=1", None),
            ("https://me:x@a.example:81/", None),
            ("tool:do/this?a=1#b", None),
            (
                "https://a.example/one%20two|3^`",
                Some("https://a.example/one%20two%7C3%5E%60"),
            ),
            (
                r#"https://a.example/?q="a b"{<c>}\d"#,
                Some("https://a.example/?q=%22a%20b%22%7B%3Cc%3E%7D%5Cd"),
            ),
            (
                "https://a.example/[a]?b[]=1",
                Some("https://a.example/%5Ba%5D?b%5B%5D=1"),
            ),
            (
                "https://a.example/#a#b|",
                Some("https://a.example/#a%23b%7C"),
            ),
            (
                "https://a.example/ü?q=100%&u=%u0041",
                Some("https://a.example/%C3%BC?q=100%25&u=%25u0041"),
            ),
            (
                "https://me@ü.example:81/one%20two",
                Some("https://me@xn--tda.example:81/one%20two"),
            ),
            (r"https://a.example\b", Some("https://a.example/b")),
        ] {
            let link = Link::parse(link).unwrap();
            assert_eq!(escaped(&link), wanted.unwrap_or(link.as_str()));
        }
    }

    #[test]
    fn a_browser_runs_when_its_own_program_does() {
        let bundle = Path::new("/Applications/C D.app");
        let of_it = |list: &str| -> Vec<i32> {
            let processes = running_programs(list);
            of_app(bundle, &processes).map(|one| one.id).collect()
        };
        assert_eq!(
            of_it(
                "    1 Ss   /sbin/launchd\n\
                 91234 S    /Applications/C D.app/Contents/MacOS/C D\n\
                   512 R+   /Applications/C D.app/Contents/MacOS/C D\n"
            ),
            [91_234, 512]
        );
        // The system asks whether the user wants to open it.
        assert!(of_it("7 T    /Applications/C D.app/Contents/MacOS/C D").is_empty());
        assert!(of_it("7 S    /Applications/C D.app/Contents/Frameworks/H").is_empty());
        assert!(of_it("7 S    /Applications/C D.app 2/Contents/MacOS/C D").is_empty());
        assert!(of_it("").is_empty());
    }

    #[test]
    fn only_starts_of_the_same_app_wait_for_each_other() {
        let first = starts_of(Path::new("/Applications/First.app"));
        let _turn = first.lock().unwrap();
        let same = starts_of(Path::new("/Applications/First.app"));
        assert!(same.try_lock().is_err());
        let other = starts_of(Path::new("/Applications/Second.app"));
        assert!(other.try_lock().is_ok());
    }

    #[test]
    fn the_sandbox_never_offers_access_to_other_windows() {
        let system = System { sandboxed: true };
        assert!(matches!(system.access(), TitleAccess::Never(_)));
        assert!(system.ask_for_access().is_err());
        assert!(
            system
                .open_permissions(DataAccess::SlackWorkspaces)
                .is_err()
        );
        assert!(system.use_menus().is_err());
        assert!(system.shortcuts().is_err());
        assert!(matches!(
            system.title(&Source::Unknown(String::new())),
            Availability::Unavailable(_)
        ));
    }

    #[test]
    fn the_sandbox_rejects_stale_destinations_before_starting_anything() {
        let system = System { sandboxed: true };
        let gone = browser("com.example.gone", "Gone", Family::Chromium);
        let plain = Place::Browser {
            browser: gone.clone(),
            profile: None,
        };
        let profile = Place::Browser {
            browser: gone.clone(),
            profile: Some(ProfileId::new("Profile 1")),
        };
        let private = Place::Private { browser: gone };
        let links = [Link::parse("https://example.com/").unwrap()];
        for (place, options) in [
            (&profile, OpenOptions::default()),
            (&private, OpenOptions::default()),
            (
                &plain,
                OpenOptions {
                    app_window: true,
                    ..OpenOptions::default()
                },
            ),
            (
                &plain,
                OpenOptions {
                    new_window: true,
                    ..OpenOptions::default()
                },
            ),
            (
                &plain,
                OpenOptions {
                    arguments: vec!["--mute-audio".into()],
                    ..OpenOptions::default()
                },
            ),
        ] {
            let error = system.open(place, &links, &options).unwrap_err();
            assert_eq!(error.opened, 0);
            assert!(error.error.0.contains("App Sandbox"), "{error:?}");
        }
    }

    #[test]
    fn the_container_is_not_the_home_of_the_user() {
        let home = Path::new("/Users/me/Library/Containers/com.stokaro.viareto/Data");
        assert_eq!(home_of_user(home), Path::new("/Users/me"));
        let plain = Path::new("/Volumes/Library/me");
        assert_eq!(home_of_user(plain), plain);
    }

    #[test]
    fn a_missing_browser_is_an_error() {
        let place = Place::Browser {
            browser: browser("com.example.gone", "Gone", Family::Other),
            profile: None,
        };
        let error = System::default()
            .open(&place, &[], &OpenOptions::default())
            .unwrap_err();
        assert!(error.error.0.contains("does not exist"), "{error:?}");
        let place = Place::app(App {
            id: "com.example.gone".into(),
            name: "Gone".to_owned(),
            path: PathBuf::new(),
            is_web_app: false,
            workspaces: Workspaces::None,
        });
        assert_eq!(
            System::default().open(&place, &[], &OpenOptions::default()),
            Err(PortError::new("Gone is not installed").into())
        );
    }

    #[test]
    fn modifier_flags_become_keys() {
        assert_eq!(keys(CGEventFlags::empty(), false), Keys::NONE);
        assert_eq!(
            keys(
                CGEventFlags::MaskSecondaryFn | CGEventFlags::MaskCommand,
                false
            ),
            Keys::NONE.with(Key::Fn).with(Key::Meta)
        );
        assert_eq!(keys(CGEventFlags::MaskAlphaShift, false), Keys::NONE);
        // A keyboard that reports the key alone.
        assert_eq!(
            keys(CGEventFlags::MaskShift, true),
            [Key::Fn, Key::Shift].into_iter().collect()
        );
    }

    #[test]
    fn nearby_days_use_the_application_language() {
        use viareto_core::text::{best, speaking};

        let now = jiff::ZonedDateTime::now();
        let before = now.yesterday().unwrap();
        let earlier = before.yesterday().unwrap();
        let now = SystemTime::try_from(now).unwrap();
        let before = SystemTime::try_from(before).unwrap();
        let earlier = SystemTime::try_from(earlier).unwrap();
        assert_eq!(relative_day(now, now).as_deref(), Some("Today"));
        speaking(best(["ru"]), || {
            assert_eq!(relative_day(now, now).as_deref(), Some("Сегодня"));
            assert_eq!(relative_day(before, now).as_deref(), Some("Вчера"));
            assert_eq!(relative_day(earlier, now), None);
        });
    }

    #[test]
    fn a_moment_is_written_the_way_of_the_user() {
        // What the words are depends on the settings of this Mac.
        let system = System::default();
        let now = system.now();
        let long_ago = now - std::time::Duration::from_secs(400 * 86_400);
        let days = [now, long_ago].map(|at| system.day(at));
        assert!(!days[0].is_empty() && days[0] != days[1], "{days:?}");
        assert!(!days[0].contains(|letter: char| letter.is_ascii_digit()));
        let [minutes, seconds] = [false, true].map(|with| system.time(now, with));
        assert!(minutes.len() < seconds.len(), "{minutes} {seconds}");
    }

    #[test]
    fn this_mac_lists_safari() {
        let system = System::default();
        let browsers = system.browsers().unwrap();
        if system.sandboxed {
            for browser in &browsers {
                let can = browser.capabilities;
                // Somebody can have added the script on this Mac.
                assert!(has_script() || !can.private_window && !can.new_window);
                assert!(has_script() || !can.arguments && !can.app_window);
                // Nobody has chosen a folder for the test.
                assert!(can.profiles || browser.data.is_none());
                assert!(can.profiles || browser.profiles.is_empty());
            }
        }
        let safari = browsers
            .iter()
            .find(|browser| browser.id == "com.apple.Safari".into())
            .expect("every Mac has Safari");
        assert_eq!(safari.family, Family::Safari);
        assert!(safari.is_browser && safari.path.exists());
        assert_eq!(system.app(&safari.id).unwrap().name, "Safari");
        assert_eq!(system.app(&"com.example.gone".into()), None);
    }
}
