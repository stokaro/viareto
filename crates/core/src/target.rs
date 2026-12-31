//! Where a link can go, and the browsers that can take it.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::browsers::EntryName;
use crate::choice::Choice;
use crate::{say, word};

/// Fields of a stored record that this version does not know. They are kept
/// and written back.
pub type Extra = Map<String, Value>;

/// The stable identity of a browser or an app: the bundle identifier on
/// macOS, the registered name or program on Windows, the desktop entry's name
/// on Linux. Compared without case, as the systems do for most of them.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct AppId(String);

impl AppId {
    pub fn new(id: impl Into<String>) -> AppId {
        AppId(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for AppId {
    fn eq(&self, other: &AppId) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for AppId {}

impl Hash for AppId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.0.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
        state.write_u8(0xff);
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<&str> for AppId {
    fn from(id: &str) -> AppId {
        AppId::new(id)
    }
}

/// The identity of a profile inside its browser. It survives a rename: the
/// profile's folder for the Chromium family, the folder or the name of a
/// classic profile for the Firefox family.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ProfileId(String);

impl ProfileId {
    pub fn new(id: impl Into<String>) -> ProfileId {
        ProfileId(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A container of Firefox in this profile, by the number that Firefox
    /// gives it. The number stays when the user renames the container.
    pub fn with_container(&self, number: u32) -> ProfileId {
        ProfileId(format!("{}{CONTAINER}{number}", self.itself()))
    }

    /// The number of the container, if this is one.
    pub fn container(&self) -> Option<u32> {
        self.0.rsplit_once(CONTAINER)?.1.parse().ok()
    }

    /// The profile that a container is in, or the profile itself.
    pub fn itself(&self) -> ProfileId {
        match self.0.rsplit_once(CONTAINER) {
            Some((profile, _)) if self.container().is_some() => ProfileId::new(profile),
            _ => self.clone(),
        }
    }
}

/// Stands between the identity of a profile and the number of a container.
const CONTAINER: &str = "#container=";

impl fmt::Display for ProfileId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A browser, or one of its profiles.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BrowserTarget {
    pub browser: AppId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileId>,
    /// The name the user saw, for a message when the browser is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// A private window of a browser, or an app that is not a browser.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AppTarget {
    pub app: AppId,
    /// One workspace of an app that is signed in to several, by its identity.
    /// The app then gets links of this one only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// An automation of the user: a shortcut on macOS, a program elsewhere.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AutomationTarget {
    /// The name of the shortcut, or the program.
    pub run: String,
    /// The program's arguments. `{context}` stands for the context file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<String>,
    /// The user has seen this automation and allowed it. One that came from
    /// an import or a command has not been.
    #[serde(default)]
    pub confirmed: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// Several browsers. Which of them gets a link is decided when it comes.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Several {
    /// In the order of the user. While it is empty, every shown browser
    /// counts, except for a short list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub among: Vec<Target>,
    /// Where a link goes when none of them applies. `None` is the primary
    /// browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otherwise: Option<Box<Target>>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// What decides among several browsers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    /// The first one that runs.
    Running,
    /// The one that was in front last.
    LastUsed,
    /// The user, in the picker. When only one is on the computer, there is
    /// nothing to ask.
    Shortlist,
}

impl Way {
    pub const ALL: [Way; 3] = [Way::Running, Way::LastUsed, Way::Shortlist];

    pub fn target(self, several: Several) -> Target {
        match self {
            Way::Running => Target::Running(several),
            Way::LastUsed => Target::LastUsed(several),
            Way::Shortlist => Target::Shortlist(several),
        }
    }

    /// The destination that follows on `old` when the user chooses this way.
    /// The browsers stay as they are. The primary browser stays as the one
    /// that stands in, because the settings name it nowhere else. A short list
    /// begins with the shown browsers, because an empty one is of no use.
    pub fn after(self, old: Option<&Target>, is_primary: bool, shown: &[Choice]) -> Target {
        let mut several = match (old.and_then(Target::several), old) {
            (Some((_, several)), _) => several.clone(),
            (None, Some(Target::Browser(_) | Target::Private(_) | Target::App(_)))
                if is_primary =>
            {
                Several {
                    otherwise: old.cloned().map(Box::new),
                    ..Several::default()
                }
            }
            _ => Several::default(),
        };
        if self == Way::Shortlist && several.among.is_empty() {
            several.among = shown.iter().map(|choice| choice.place.target()).collect();
        }
        self.target(several)
    }

    /// The words at the beginning of a sentence.
    pub fn title(self) -> &'static str {
        match self {
            Way::Running => word!("group-running"),
            Way::LastUsed => word!("group-last"),
            Way::Shortlist => word!("group-shortlist"),
        }
    }

    /// Why none of the browsers applies.
    pub fn none(self) -> &'static str {
        match self {
            Way::Running => word!("group-not-running"),
            Way::LastUsed => word!("group-no-last"),
            Way::Shortlist => word!("group-none"),
        }
    }
}

/// Where a link goes.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Target {
    Browser(BrowserTarget),
    /// A private window. It takes no profile and no new-window option.
    Private(AppTarget),
    App(AppTarget),
    /// The picker asks.
    Prompt,
    /// The link does not open. Only a rule can say so.
    Nothing,
    /// The link goes to the clipboard and does not open. Only a rule can say
    /// so.
    Copy,
    /// The rule has a destination on another system and none on this one, see
    /// [`crate::sync`]. No link matches it here.
    Absent,
    Automation(AutomationTarget),
    Running(Several),
    LastUsed(Several),
    Shortlist(Several),
    /// A destination of another version. It is kept, and a link never opens
    /// there.
    #[serde(untagged)]
    Unknown(Value),
}

impl Target {
    pub fn browser(id: impl Into<AppId>) -> Target {
        Target::Browser(BrowserTarget {
            browser: id.into(),
            profile: None,
            label: None,
            extra: Extra::new(),
        })
    }

    pub fn profile(id: impl Into<AppId>, profile: impl Into<String>) -> Target {
        Target::Browser(BrowserTarget {
            browser: id.into(),
            profile: Some(ProfileId::new(profile)),
            label: None,
            extra: Extra::new(),
        })
    }

    pub fn private(id: impl Into<AppId>) -> Target {
        Target::Private(AppTarget {
            app: id.into(),
            workspace: None,
            label: None,
            extra: Extra::new(),
        })
    }

    pub fn app(id: impl Into<AppId>) -> Target {
        Target::App(AppTarget {
            app: id.into(),
            workspace: None,
            label: None,
            extra: Extra::new(),
        })
    }

    pub fn workspace(id: impl Into<AppId>, workspace: impl Into<String>) -> Target {
        Target::App(AppTarget {
            app: id.into(),
            workspace: Some(workspace.into()),
            label: None,
            extra: Extra::new(),
        })
    }

    /// Whether both name the same place. Labels and unknown fields do not
    /// count.
    pub fn is_same(&self, other: &Target) -> bool {
        match (self, other) {
            (Target::Browser(one), Target::Browser(two)) => {
                one.browser == two.browser && one.profile == two.profile
            }
            (Target::Private(one), Target::Private(two)) | (Target::App(one), Target::App(two)) => {
                one.app == two.app && one.workspace == two.workspace
            }
            (Target::Prompt, Target::Prompt)
            | (Target::Nothing, Target::Nothing)
            | (Target::Copy, Target::Copy)
            | (Target::Absent, Target::Absent) => true,
            (Target::Automation(one), Target::Automation(two)) => {
                one.run == two.run && one.arguments == two.arguments
            }
            (Target::Running(one), Target::Running(two))
            | (Target::LastUsed(one), Target::LastUsed(two))
            | (Target::Shortlist(one), Target::Shortlist(two)) => {
                let alike = |(one, two): (&Target, &Target)| one.is_same(two);
                one.among.len() == two.among.len()
                    && one.among.iter().zip(&two.among).all(alike)
                    && match (&one.otherwise, &two.otherwise) {
                        (Some(one), Some(two)) => one.is_same(two),
                        (one, two) => one.is_none() && two.is_none(),
                    }
            }
            (Target::Unknown(one), Target::Unknown(two)) => one == two,
            _ => false,
        }
    }

    /// The browser or app a link is handed to.
    pub fn app_id(&self) -> Option<&AppId> {
        match self {
            Target::Browser(target) => Some(&target.browser),
            Target::Private(target) | Target::App(target) => Some(&target.app),
            Target::Prompt
            | Target::Nothing
            | Target::Copy
            | Target::Absent
            | Target::Automation(_)
            | Target::Running(_)
            | Target::LastUsed(_)
            | Target::Shortlist(_)
            | Target::Unknown(_) => None,
        }
    }

    /// The list of a destination that names several browsers.
    pub fn several(&self) -> Option<(Way, &Several)> {
        match self {
            Target::Running(several) => Some((Way::Running, several)),
            Target::LastUsed(several) => Some((Way::LastUsed, several)),
            Target::Shortlist(several) => Some((Way::Shortlist, several)),
            _ => None,
        }
    }

    pub fn several_mut(&mut self) -> Option<&mut Several> {
        match self {
            Target::Running(several) | Target::LastUsed(several) | Target::Shortlist(several) => {
                Some(several)
            }
            _ => None,
        }
    }

    /// This destination, and the ones that it names.
    pub fn with_parts(&self) -> impl Iterator<Item = &Target> {
        let several = self.several().map(|(_, several)| several);
        let parts = several
            .into_iter()
            .flat_map(|several| several.among.iter().chain(several.otherwise.as_deref()));
        std::iter::once(self).chain(parts)
    }

    /// The name for a message, from what is stored alone.
    pub fn label(&self) -> String {
        match self {
            Target::Browser(target) => {
                target
                    .label
                    .clone()
                    .unwrap_or_else(|| match &target.profile {
                        Some(profile) => say!(
                            "name-profile",
                            name = target.browser.as_str(),
                            profile = profile.as_str()
                        ),
                        None => target.browser.to_string(),
                    })
            }
            Target::Private(target) => {
                let name = target.label.as_deref().unwrap_or(target.app.as_str());
                say!("name-private", name = name)
            }
            Target::App(target) => target
                .label
                .clone()
                .unwrap_or_else(|| target.app.to_string()),
            Target::Prompt => say!("place-picker"),
            Target::Nothing => say!("place-nothing"),
            Target::Copy => say!("place-clipboard"),
            Target::Absent => say!("place-absent"),
            Target::Automation(target) => target.run.clone(),
            Target::Running(_) => say!("place-running"),
            Target::LastUsed(_) => say!("place-last"),
            Target::Shortlist(_) => say!("place-shortlist"),
            Target::Unknown(_) => say!("place-unknown"),
        }
    }
}

/// The engine family of a browser. It decides which switches it takes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Family {
    Chromium,
    Firefox,
    Safari,
    /// A browser that opens links and offers nothing else Viareto knows.
    Other,
}

/// What a browser can do beyond opening a link.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Capabilities {
    pub profiles: bool,
    pub private_window: bool,
    pub new_window: bool,
    /// Opens a link without coming to the front.
    pub background: bool,
    /// Shows a page in a window without tabs and an address bar.
    pub app_window: bool,
    /// Takes more arguments from the user.
    pub arguments: bool,
}

/// A profile of a browser, or a container of Firefox in one of its profiles.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Profile {
    pub id: ProfileId,
    /// For a container the profile comes first, when the browser has several.
    pub name: String,
    /// The picture the browser shows for it, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<Container>,
}

/// A container of Firefox: tabs with cookies of their own.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Container {
    pub number: u32,
    pub name: String,
    /// The names that Firefox uses, such as `orange` and `briefcase`.
    pub color: String,
    pub icon: String,
}

impl Container {
    /// The color of the tabs in Firefox: red, green and blue.
    /// <https://github.com/mozilla-firefox/firefox/blob/main/browser/components/contextualidentity/content/usercontext.css>
    pub fn rgb(&self) -> [u8; 3] {
        match self.color.as_str() {
            "blue" => [0x37, 0xad, 0xff],
            // The second name is the one of Firefox 153 and before.
            "cyan" | "turquoise" => [0x00, 0xc7, 0x9a],
            "green" => [0x51, 0xcd, 0x00],
            "yellow" => [0xff, 0xcb, 0x00],
            "orange" => [0xff, 0x9f, 0x00],
            "red" => [0xff, 0x61, 0x3d],
            "pink" => [0xff, 0x4b, 0xda],
            "purple" => [0xaf, 0x51, 0xf5],
            "violet" => [0x76, 0x4e, 0xdd],
            // Firefox takes the color of the text, which is no color here.
            _ => [0x7c, 0x7c, 0x7d],
        }
    }
}

/// An installed browser.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Browser {
    pub id: AppId,
    pub name: String,
    pub family: Family,
    pub capabilities: Capabilities,
    /// The application bundle, program or desktop entry.
    pub path: PathBuf,
    /// The app calls itself a browser. A terminal or a chat app that only
    /// registers for web links does not, and is hidden until the user shows
    /// it.
    pub is_browser: bool,
    pub profiles: Vec<Profile>,
    /// The folder with the browser's data, as the browser names it. Its
    /// profiles are below it.
    #[serde(skip)]
    pub data: Option<PathBuf>,
    /// Why the browser's list of profiles could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profiles_unknown: Option<ProfilesUnknown>,
    /// Firefox has containers in a profile where the extension of Viareto
    /// cannot open them, so they are not in the list.
    #[serde(skip)]
    pub closed_containers: bool,
    /// The entry of the registry of browsers that says all this.
    pub entry: Option<EntryName>,
}

/// A workspace that a desktop app is signed in to. Viareto reads nothing else
/// about it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Workspace {
    pub id: String,
    /// The first part of its address: `acme` of `acme.slack.com`.
    pub domain: String,
    pub name: String,
}

/// What is known about the workspaces of an app.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Workspaces {
    /// The app has no such thing, or Viareto does not know where it keeps it.
    #[default]
    None,
    Known(Vec<Workspace>),
    Unknown(ProfilesUnknown),
}

impl Workspaces {
    /// For an app that handles workspaces, distinguish a known empty list
    /// from a missing reader or a failure to load the list.
    pub fn listed(&self) -> Result<&[Workspace], ProfilesUnknown> {
        match self {
            Workspaces::Known(all) => Ok(all),
            Workspaces::Unknown(why) => Err(*why),
            Workspaces::None => Err(ProfilesUnknown::Unreadable),
        }
    }

    pub fn all(&self) -> &[Workspace] {
        self.listed().unwrap_or_default()
    }

    pub fn find(&self, id: &str) -> Option<&Workspace> {
        self.all().iter().find(|workspace| workspace.id == id)
    }
}

/// Why a list of profiles is not known. An empty list is not an unknown one.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProfilesUnknown {
    /// The system keeps other apps out of the browser's data until the user
    /// allows it.
    NotPermitted,
    /// The sandbox of this edition keeps Viareto out until the user chooses the
    /// folder with the browser's data.
    NotChosen,
    Unreadable,
    /// The browser shows its profiles only in its menu, and the user has not
    /// said that Viareto shall use that.
    MenuUnused,
    /// The user has said it, and the system does not let Viareto use the menu.
    MenuNotPermitted,
    /// The browser has not run since then, and only shows its menu while it
    /// runs.
    MenuNotSeen,
}

impl Browser {
    pub fn profile(&self, id: &ProfileId) -> Option<&Profile> {
        self.profiles.iter().find(|profile| &profile.id == id)
    }

    /// The profiles without their containers.
    pub fn own_profiles(&self) -> impl Iterator<Item = &Profile> {
        let profiles = self.profiles.iter();
        profiles.filter(|profile| profile.container.is_none())
    }

    pub fn has_several_profiles(&self) -> bool {
        self.own_profiles().nth(1).is_some()
    }

    /// Whether a link can be sent to this profile. While the list is unknown,
    /// the user's earlier choice counts, unless it leads out of the browser's
    /// data. A container does not count then, because the same files say
    /// whether it can be opened.
    pub fn takes_profile(&self, id: &ProfileId) -> bool {
        self.capabilities.profiles
            && (self.profile(id).is_some()
                || (self.profiles_unknown.is_some()
                    && id.container().is_none()
                    && is_below(id.as_str())))
    }

    /// The profile for a container that is not there. A browser with one
    /// profile starts without naming it.
    pub fn without_container(&self, id: &ProfileId) -> Option<ProfileId> {
        let profile = id.itself();
        let is_needed = self.has_several_profiles() || self.profiles_unknown.is_some();
        (is_needed && self.takes_profile(&profile)).then_some(profile)
    }
}

/// Whether a path stays in the folder it is relative to.
pub(crate) fn is_below(path: &str) -> bool {
    let mut parts = Path::new(path).components().peekable();
    parts.peek().is_some()
        && !path.contains('\\')
        && parts.all(|part| matches!(part, Component::Normal(_)))
}

/// How a link is opened, beside where.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct OpenOptions {
    /// Leave the browser behind the current app.
    pub background: bool,
    pub new_window: bool,
    /// Show the page in a window without tabs and an address bar.
    #[serde(skip_serializing_if = "is_false")]
    pub app_window: bool,
    /// What the browser gets on top. See [`Launch`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<String>,
}

impl OpenOptions {
    /// The destination and the options together, in the order of the language.
    pub fn in_words(&self, name: &str) -> String {
        say!(
            "place-options",
            name = name,
            background = self.background,
            window = self.new_window,
            app = self.app_window,
            arguments = !self.arguments.is_empty(),
            values = self.arguments.join(" ")
        )
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// Stands for the link in an argument.
pub const LINK: &str = "{link}";

/// Arguments that the user adds to the start of a browser. Each one is passed
/// as it is, and no shell reads it.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Launch {
    /// `{link}` stands for the link. Without it the link comes after them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<String>,
    /// The user has seen them and allowed them. An argument can make a browser
    /// run a program, so what comes from an import has not been.
    #[serde(default)]
    pub confirmed: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Launch {
    /// Whether there is nothing to store.
    pub fn is_empty(&self) -> bool {
        self.arguments.is_empty() && self.extra.is_empty()
    }

    pub fn waits_for_consent(&self) -> bool {
        !self.arguments.is_empty() && !self.confirmed
    }

    /// The arguments that count.
    pub fn allowed(&self) -> &[String] {
        match self.confirmed {
            true => &self.arguments,
            false => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_options_of_a_launch_are_part_of_the_destination() {
        let name = "Work { $window }";
        assert_eq!(OpenOptions::default().in_words(name), name);
        let options = OpenOptions {
            background: true,
            new_window: true,
            arguments: vec!["--profile".to_owned(), "A B".to_owned()],
            ..OpenOptions::default()
        };
        assert_eq!(
            options.in_words(name),
            "Work { $window }, in the background, in a new window, with --profile A B"
        );
        let app = OpenOptions {
            app_window: true,
            ..OpenOptions::default()
        };
        assert_eq!(app.in_words("Mail"), "Mail, as an app window");
    }

    #[test]
    fn identities_ignore_case() {
        assert_eq!(AppId::from("com.Google.Chrome"), "com.google.chrome".into());
        assert_ne!(AppId::from("a"), "b".into());
    }

    #[test]
    fn a_container_is_a_part_of_its_profile() {
        let profile = ProfileId::new("Profiles/ab#c.default");
        assert_eq!(
            (profile.container(), profile.itself()),
            (None, profile.clone())
        );
        let work = profile.with_container(2);
        assert_eq!(work.as_str(), "Profiles/ab#c.default#container=2");
        assert_eq!(
            (work.container(), work.itself()),
            (Some(2), profile.clone())
        );
        assert_eq!(work.with_container(7), profile.with_container(7));
        // A folder can have any name.
        let odd = ProfileId::new("a#container=b");
        assert_eq!((odd.container(), odd.itself()), (None, odd.clone()));
    }

    #[test]
    fn a_target_survives_a_round_trip_with_unknown_fields() {
        for stored in [
            json!({ "type": "browser", "browser": "com.google.Chrome" }),
            json!({ "type": "browser", "browser": "x", "profile": "Profile 1", "label": "Work", "added": 1 }),
            json!({ "type": "private", "app": "x" }),
            json!({ "type": "app", "app": "x", "later": [true] }),
            json!({ "type": "prompt" }),
            json!({ "type": "automation", "run": "Save", "confirmed": false }),
            json!({ "type": "teleport", "where": { "x": 1 } }),
            json!({ "type": "browser" }),
        ] {
            let target: Target = serde_json::from_value(stored.clone()).unwrap();
            assert_eq!(serde_json::to_value(&target).unwrap(), stored);
        }
    }

    #[test]
    fn a_target_of_another_version_is_unknown_and_not_an_error() {
        for stored in [json!({ "type": "teleport" }), json!({ "type": "browser" })] {
            let target: Target = serde_json::from_value(stored).unwrap();
            assert!(matches!(target, Target::Unknown(_)));
            assert_eq!(target.app_id(), None);
        }
    }

    #[test]
    fn the_same_place_does_not_depend_on_its_label() {
        let mut named = Target::browser("x");
        if let Target::Browser(target) = &mut named {
            target.label = Some("X".to_owned());
        }
        assert!(named.is_same(&Target::browser("X")));
        assert!(!named.is_same(&Target::profile("x", "Default")));
        assert!(!named.is_same(&Target::private("x")));
    }

    #[test]
    fn a_label_names_the_place_even_without_a_stored_name() {
        assert_eq!(Target::profile("x", "Default").label(), "x (Default)");
        assert_eq!(Target::private("x").label(), "x (private window)");
    }
}
