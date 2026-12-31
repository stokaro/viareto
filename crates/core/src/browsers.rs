//! What Viareto knows about browsers: which family one belongs to, how its
//! profiles are stored, and which switches open a link in one.
//!
//! The knowledge about single browsers is data, in `data/browsers.json`. A
//! browser that is not there still opens links; it only has no profiles and
//! no private window. The same goes for one that nobody has verified on this
//! system. A file of the user can add browsers and replace entries, see
//! [`add_local`].

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::feature::Platform;
use crate::link::Link;
use crate::ports::Place;
use crate::say;
use crate::target::{
    AppId, Browser, Capabilities, Container, Family, LINK, OpenOptions, Profile, ProfileId,
    is_below,
};

/// Viareto's own identities. It is never listed as a browser and never gets a
/// link from itself.
pub const OWN_IDS: &[&str] = &["com.stokaro.viareto", "viareto"];

const DATA: &str = include_str!("../data/browsers.json");
const VERSION: u32 = 1;

/// What is known about one browser.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    /// The name of the entry, for diagnostics.
    pub key: String,
    pub family: Family,
    /// The switch for a private window, when it is not the family's own.
    #[serde(default)]
    private: Option<String>,
    /// Whether a link can be opened in a chosen profile.
    #[serde(default = "yes")]
    profiles: bool,
    #[serde(default = "yes", rename = "private-window")]
    private_window: bool,
    /// Whether the switch `--app=` of Chromium opens a window without tabs. A
    /// browser that does not know it loses the link, so somebody has tried it.
    #[serde(default, rename = "app-window")]
    app_window: bool,
    /// Whether the browser opens a link from a file that names the profile too,
    /// which Chromium has on macOS. Edge declares such files and downloads
    /// them, so the link is lost there. Somebody has tried it.
    #[serde(default, rename = "profile-file")]
    profile_file: bool,
    #[serde(default)]
    macos: Vec<String>,
    #[serde(default)]
    windows: Vec<String>,
    #[serde(default)]
    linux: Vec<String>,
    /// The program on Windows, such as `zen.exe`. Browsers that are made from
    /// Firefox can register under its name, and only the program tells them
    /// apart.
    #[serde(default)]
    programs: Vec<String>,
    /// The exit status on Windows of a second start that gave the link to the
    /// browser that runs, when it is not the one for success.
    #[serde(default, rename = "second-start")]
    second_start: Option<i32>,
    #[serde(default)]
    data: DataFolders,
    /// The project that an entry was taken from, see `THIRD_PARTY_NOTICES.md`.
    #[serde(default)]
    #[cfg_attr(not(test), expect(dead_code, reason = "a mark for a reader"))]
    origin: Option<String>,
    #[serde(default)]
    verified: Evidence,
}

/// Where a browser keeps its data on each platform, relative to the folder
/// the platform has for it. The first one that has the browser's list of
/// profiles counts.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFolders {
    #[serde(default)]
    macos: Vec<String>,
    #[serde(default)]
    windows: Vec<String>,
    /// Below the configuration folder, or below the home folder when it
    /// starts with `~/`.
    #[serde(default)]
    linux: Vec<String>,
}

/// How the identity and the folder were verified on each platform: the
/// documentation of the vendor, or an installation with its version and the
/// day. Without it the entry does not count there.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    macos: Option<String>,
    windows: Option<String>,
    linux: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Router {
    #[expect(dead_code, reason = "for a reader")]
    name: String,
    ids: Vec<String>,
    #[expect(dead_code, reason = "evidence for a reader")]
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema_version: u32,
    browsers: Vec<Known>,
    #[serde(default)]
    routers: Vec<Router>,
}

static REGISTRY: LazyLock<Registry> =
    LazyLock::new(|| serde_json::from_str(DATA).expect("a test reads the committed registry"));

/// The entries of the user, from the start of the program to its end.
static LOCAL: OnceLock<Vec<Known>> = OnceLock::new();

/// What a file of the user changes, by the names of the entries.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Local {
    pub added: Vec<String>,
    pub replaced: Vec<String>,
}

/// Reads a file with the form of `data/browsers.json`. An entry with the name
/// of a known one replaces it.
pub fn read_local(content: &[u8]) -> Result<(Vec<Known>, Local), String> {
    let registry: Registry = serde_json::from_slice(content).map_err(|error| error.to_string())?;
    if registry.schema_version != VERSION {
        return Err(say!(
            "browser-file-version",
            found = registry.schema_version,
            version = VERSION
        ));
    }
    let mut local = Local::default();
    for known in &registry.browsers {
        let is_there = REGISTRY.browsers.iter().any(|it| it.key == known.key);
        let names = if is_there {
            &mut local.replaced
        } else {
            &mut local.added
        };
        names.push(known.key.clone());
    }
    Ok((registry.browsers, local))
}

/// Uses the user's file. A program calls it once, before it looks for
/// browsers. A file with a mistake changes nothing, and the diagnostics show
/// the mistake.
pub fn add_local(content: &[u8]) {
    if let Ok((browsers, _)) = read_local(content) {
        // A second call would come from a test.
        let _ = LOCAL.set(browsers);
    }
}

/// The entry that a browser was found by.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EntryName {
    pub key: String,
    pub from: Origin,
    /// Whether the entry counts on this platform.
    pub verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    Viareto,
    /// The file of the user, who answers for it.
    User,
}

fn entry(id: &AppId, path: &Path, platform: Platform) -> Option<(&'static Known, Origin)> {
    let local: &'static [Known] = LOCAL.get().map_or(&[], Vec::as_slice);
    let is_replaced = |known: &Known| local.iter().any(|it| it.key == known.key);
    let own = local.iter().map(|known| (known, Origin::User));
    let listed = REGISTRY.browsers.iter();
    let listed = listed.filter(|known| !is_replaced(known));
    let mut all = own.chain(listed.map(|known| (known, Origin::Viareto)));
    all.find(|(known, _)| known.is(id, path, platform))
}

/// The entries of Viareto that count on this platform.
pub fn verified(platform: Platform) -> impl Iterator<Item = &'static Known> {
    let mut all = REGISTRY.browsers.iter();
    std::iter::from_fn(move || all.find(|known| known.is_verified(platform)))
}

/// The entry for a browser that counts on this platform. `path` is its
/// program on Windows.
pub fn known(id: &AppId, path: &Path, platform: Platform) -> Option<&'static Known> {
    let (known, origin) = entry(id, path, platform)?;
    (origin == Origin::User || known.is_verified(platform)).then_some(known)
}

/// The browser with this identity. The identity can come from another system,
/// or from another package of the same browser. Then the browser is the one
/// with the same entry, which is `false` in the answer.
pub fn find<'a>(browsers: &'a [Browser], id: &AppId) -> Option<(&'a Browser, bool)> {
    if let Some(browser) = browsers.iter().find(|browser| browser.id == *id) {
        return Some((browser, true));
    }
    let mut platforms = Platform::ALL.into_iter();
    let (known, _) = platforms.find_map(|platform| entry(id, Path::new(""), platform))?;
    let is_same = |browser: &&Browser| {
        let entry = browser.entry.as_ref();
        entry.is_some_and(|entry| entry.key == known.key)
    };
    browsers
        .iter()
        .find(is_same)
        .map(|browser| (browser, false))
}

/// Whether Viareto knows this browser of one platform on another one too.
pub fn is_on_both(id: &AppId, from: Platform, to: Platform) -> bool {
    let entry = entry(id, Path::new(""), from);
    entry.is_some_and(|(known, _)| !known.ids(to).is_empty())
}

/// The name of the entry for a browser, whether it counts or not.
pub fn entry_name(id: &AppId, path: &Path, platform: Platform) -> Option<EntryName> {
    let (known, from) = entry(id, path, platform)?;
    Some(EntryName {
        key: known.key.clone(),
        from,
        verified: from == Origin::User || known.is_verified(platform),
    })
}

/// Whether the app is Viareto itself.
pub fn is_own(id: &AppId) -> bool {
    OWN_IDS.iter().any(|own| *id == AppId::new(*own))
}

/// Whether the app is Viareto or another link router. Neither is a place to
/// send a link to: it would only be routed again.
pub fn is_router(id: &AppId) -> bool {
    is_own(id)
        || REGISTRY
            .routers
            .iter()
            .flat_map(|router| &router.ids)
            .any(|listed| *id == AppId::new(listed.as_str()))
}

/// Windows adds a suffix to the name of a browser that was installed for one
/// user or more than once: `Firefox-308046B0AF4A39CB`,
/// `Google Chrome.ABCDEFGH`. After the name of a package come its publisher
/// and the app in it: `Mozilla.Firefox_0123456789abc!App`.
fn is_named(id: &str, listed: &str, platform: Platform) -> bool {
    if platform != Platform::Windows {
        return id.eq_ignore_ascii_case(listed);
    }
    let Some(start) = id.get(..listed.len()) else {
        return false;
    };
    let rest = &id[listed.len()..];
    let is_word =
        |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let is_package = |rest: &str| {
        rest.split_once('!')
            .is_some_and(|(publisher, app)| is_word(publisher) && !app.is_empty())
    };
    start.eq_ignore_ascii_case(listed)
        && (rest.is_empty()
            || rest.strip_prefix(['.', '-']).is_some_and(is_word)
            || rest.strip_prefix('_').is_some_and(is_package))
}

impl Known {
    /// Whether an app with this identity and this program is the browser.
    fn is(&self, id: &AppId, path: &Path, platform: Platform) -> bool {
        let mut ids = self.ids(platform).iter();
        if !ids.any(|listed| is_named(id.as_str(), listed, platform)) {
            return false;
        }
        let path = path.to_string_lossy();
        let program = path.rsplit(['\\', '/']).next();
        // An app from a package has an identity that nobody else has, and its
        // path can be no program.
        let program = program.filter(|name| {
            let is_program = name.to_ascii_lowercase().ends_with(".exe");
            platform == Platform::Windows && is_program && !id.as_str().contains('!')
        });
        program.is_none_or(|program| {
            let mut programs = self.programs.iter();
            self.programs.is_empty() || programs.any(|name| name.eq_ignore_ascii_case(program))
        })
    }

    fn is_verified(&self, platform: Platform) -> bool {
        let how = match platform {
            Platform::Macos => &self.verified.macos,
            Platform::Windows => &self.verified.windows,
            Platform::Linux => &self.verified.linux,
        };
        how.is_some()
    }

    /// The names that the platform has for the browser.
    pub fn ids(&self, platform: Platform) -> &[String] {
        match platform {
            Platform::Macos => &self.macos,
            Platform::Windows => &self.windows,
            Platform::Linux => &self.linux,
        }
    }

    /// The programs on Windows, when the name of the browser is not enough.
    pub fn programs(&self) -> &[String] {
        &self.programs
    }

    /// Whether a file can say which profile gets the link.
    pub fn takes_profile_file(&self) -> bool {
        self.profile_file
    }

    /// The exit status that means "the browser that runs has the link".
    pub fn second_start(&self) -> Option<i32> {
        self.second_start
    }

    /// The folders the browser may keep its data in.
    pub fn data(&self, platform: Platform) -> &[String] {
        match platform {
            Platform::Macos => &self.data.macos,
            Platform::Windows => &self.data.windows,
            Platform::Linux => &self.data.linux,
        }
    }
}

/// What a browser can do, from its registry entry.
pub fn capabilities(known: Option<&Known>, platform: Platform) -> Capabilities {
    let family = known.map_or(Family::Other, |known| known.family);
    let switches = matches!(family, Family::Chromium | Family::Firefox);
    Capabilities {
        profiles: switches && known.is_some_and(|known| known.profiles),
        private_window: switches && known.is_some_and(|known| known.private_window),
        new_window: switches,
        // Chromium brings itself forward on macOS whatever the launch asks
        // for. Elsewhere the option is an attempt for every browser.
        background: platform != Platform::Macos || family != Family::Chromium,
        app_window: family == Family::Chromium && known.is_some_and(|known| known.app_window),
        arguments: switches,
    }
}

/// The starts of a browser's program that open links in a place, with the
/// arguments of each. There is one for all links, or one for each link when
/// the user wants a link at a certain place or a window of its own.
pub fn launches(
    place: &Place,
    links: &[Link],
    options: &OpenOptions,
    platform: Platform,
) -> Vec<Vec<String>> {
    let is_apart = options.app_window || options.arguments.iter().any(|it| it.contains(LINK));
    if links.len() < 2 || !is_apart {
        return vec![arguments(place, links, options, platform)];
    }
    let links = links.iter().map(std::slice::from_ref);
    links
        .map(|link| arguments(place, link, options, platform))
        .collect()
}

/// The arguments of one start. A link always starts with its scheme, so none
/// can be read as a switch, and it is a part of one argument.
fn arguments(
    place: &Place,
    links: &[Link],
    options: &OpenOptions,
    platform: Platform,
) -> Vec<String> {
    let has_place = options.arguments.iter().any(|it| it.contains(LINK));
    let own = options.arguments.iter().filter_map(|argument| {
        let link = links.first().map_or("", Link::as_str);
        let is_fine = !links.is_empty() || !argument.contains(LINK);
        is_fine.then(|| argument.replace(LINK, link))
    });
    let links = if has_place { &[] } else { links };
    let links = links.iter().map(ToString::to_string);
    let (browser, profile, private) = match place {
        Place::Browser { browser, profile } => (browser, profile.as_ref(), false),
        Place::Private { browser } => (browser, None, true),
        Place::App { .. } => return links.collect(),
    };
    // Firefox has no switch for a container. See `Place::without_container`.
    let itself = profile.map(ProfileId::itself);
    let profile = itself.as_ref();
    let mut arguments = Vec::new();
    match browser.family {
        Family::Chromium => {
            if let Some(profile) = profile {
                arguments.push(format!("--profile-directory={profile}"));
            }
            if private {
                let switch = known(&browser.id, &browser.path, platform)
                    .and_then(|known| known.private.as_deref())
                    .unwrap_or("--incognito");
                arguments.push(switch.to_owned());
            } else if options.new_window {
                arguments.push("--new-window".to_owned());
            }
            arguments.extend(own);
            match options.app_window {
                true => arguments.extend(links.map(|link| format!("--app={link}"))),
                false => arguments.extend(links),
            }
        }
        Family::Firefox => {
            // The name of a profile can change, and two can share one. Its
            // folder is what Firefox itself uses to start one.
            if let (Some(profile), Some(data)) = (profile, &browser.data) {
                let mut folder = data.clone();
                folder.extend(Path::new(profile.as_str()));
                arguments.push("--profile".to_owned());
                arguments.push(folder.display().to_string());
            }
            let switch = match (private, options.new_window) {
                (true, _) => Some("--private-window"),
                (false, true) => Some("--new-window"),
                (false, false) => None,
            };
            arguments.extend(own);
            let before = arguments.len();
            for link in links {
                arguments.extend(switch.map(str::to_owned));
                arguments.push(link);
            }
            if private && arguments.len() == before && !has_place {
                arguments.push("--private-window".to_owned());
            }
        }
        Family::Safari | Family::Other => arguments.extend(links),
    }
    arguments
}

/// The profiles in the `Local State` file of a Chromium browser. Unknown and
/// broken parts are passed over. `data` is the folder the file is in.
pub fn chromium_profiles(local_state: &[u8], data: &Path) -> Vec<Profile> {
    let Ok(state) = serde_json::from_slice::<Value>(local_state) else {
        return Vec::new();
    };
    let Some(cache) = state["profile"]["info_cache"].as_object() else {
        return Vec::new();
    };
    let order: Vec<&str> = state["profile"]["profiles_order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let place = |folder: &str| {
        let listed = order.iter().position(|listed| *listed == folder);
        (
            listed.unwrap_or(usize::MAX),
            folder != "Default",
            folder.len(),
            folder.to_owned(),
        )
    };
    let mut profiles: Vec<Profile> = cache
        .iter()
        // The profile is a folder beside the file. A name that leads
        // elsewhere is not one.
        .filter(|(folder, _)| is_plain_name(folder))
        .map(|(folder, entry)| {
            let text = |name: &str| {
                entry[name]
                    .as_str()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
            };
            let picture = text("gaia_picture_file_name")
                .filter(|name| is_plain_name(name))
                .map(|name| data.join(folder).join(name));
            Profile {
                id: ProfileId::new(folder.as_str()),
                name: text("name").unwrap_or(folder).to_owned(),
                picture,
                container: None,
            }
        })
        .collect();
    profiles.sort_by_cached_key(|profile| place(profile.id.as_str()));
    profiles
}

/// Chromium starts a page as an app with this switch.
pub const WEB_APP: &str = "--app-id=";

/// The page a web app of Chromium begins with. It opens the first page of the
/// app instead of a link that is an argument of its own. The switch takes one
/// link. <https://chromium.googlesource.com/chromium/src/+/main/chrome/common/chrome_switches.cc>
pub const WEB_APP_PAGE: &str = "--app-launch-url-for-shortcuts-menu-item=";

/// The profile that a web app starts with on macOS, from the `Local State`
/// file of its browser. An app can be in several profiles. Then it is one of
/// those that were open when the app ended.
pub fn profile_of_web_app(local_state: &[u8], app: &str) -> Option<ProfileId> {
    let state = serde_json::from_slice::<Value>(local_state).ok()?;
    let list = |name: &str| -> Vec<String> {
        let folders = state["app_shims"][app][name].as_array();
        let folders = folders.into_iter().flatten().filter_map(Value::as_str);
        folders
            .filter(|folder| is_plain_name(folder))
            .map(str::to_owned)
            .collect()
    };
    let installed = list("installed_profiles");
    let last = list("last_active_profiles")
        .into_iter()
        .find(|folder| installed.contains(folder));
    last.or_else(|| installed.into_iter().next())
        .map(ProfileId::new)
}

/// A profile in the `profiles.ini` of a Firefox browser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    pub profile: Profile,
    /// The group the profile stands for, since Firefox 138. The file only
    /// has the profile of the group that was used last.
    pub group: Option<String>,
}

/// A profile in the database of a profile group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
    pub path: String,
    pub name: String,
    /// The name of a picture of Firefox, or of a file of the user's.
    pub avatar: String,
}

/// The profiles in the `profiles.ini` of a Firefox browser. The identity is
/// the path in the file: it stays when the user renames the profile. One
/// outside the browser's folder is left out.
pub fn firefox_profiles(profiles_ini: &str) -> Vec<Listed> {
    let mut sections: Vec<(u32, BTreeMap<String, String>)> = Vec::new();
    let mut in_profile = false;
    for line in profiles_ini.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            let number = name
                .strip_prefix("Profile")
                .and_then(|number| number.parse().ok());
            in_profile = number.is_some();
            sections.extend(number.map(|number| (number, BTreeMap::new())));
        } else if in_profile
            && let (Some((_, section)), Some((key, value))) =
                (sections.last_mut(), line.split_once('='))
        {
            section.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    sections.sort_by_key(|(number, _)| *number);
    sections
        .into_iter()
        .filter_map(|(_, mut section)| {
            let path = section.remove("path").filter(|path| is_below(path))?;
            if section.get("isrelative").is_some_and(|value| value == "0") {
                return None;
            }
            Some(Listed {
                profile: Profile {
                    name: section
                        .remove("name")
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| path.clone()),
                    id: ProfileId::new(path),
                    picture: None,
                    container: None,
                },
                group: section.remove("storeid").filter(|id| is_plain_name(id)),
            })
        })
        .collect()
}

/// Puts the members of each group in the place of the profile that stands
/// for it. `read` returns the members of a group, or nothing when its
/// database cannot be read; the profile then stays as it is.
pub fn with_groups(
    listed: Vec<Listed>,
    data: &Path,
    mut read: impl FnMut(&str) -> Vec<Member>,
) -> Vec<Profile> {
    let mut profiles: Vec<Profile> = Vec::new();
    for Listed { profile, group } in listed {
        let members: Vec<Profile> = group
            .map(|group| read(&group))
            .unwrap_or_default()
            .into_iter()
            .map(|member| Member {
                // `profiles.ini` has slashes on every system, the database
                // of a group has backslashes on Windows.
                path: member.path.replace('\\', "/"),
                ..member
            })
            .filter(|member| is_below(&member.path))
            .map(|member| Profile {
                name: match member.name.trim() {
                    "" => member.path.clone(),
                    name => name.to_owned(),
                },
                id: ProfileId::new(member.path),
                picture: is_plain_name(&member.avatar)
                    .then(|| data.join(GROUPS).join("avatars").join(member.avatar)),
                container: None,
            })
            .collect();
        let entries = if members.is_empty() {
            vec![profile]
        } else {
            members
        };
        for entry in entries {
            if !profiles.iter().any(|profile| profile.id == entry.id) {
                profiles.push(entry);
            }
        }
    }
    profiles
}

/// The containers in the `containers.json` of a Firefox profile, in its order.
/// Firefox keeps some for itself, and those are left out.
///
/// The first four have no name until the user changes it, because Firefox
/// translates it. Versions up to 153 have the key of the translation instead.
pub fn containers(containers_json: &[u8]) -> Vec<Container> {
    // Browser Picker names these containers in its rules. They are names
    // for matching, like the names Firefox gives us in the same field.
    const FIRST: [&str; 4] = ["Personal", "Work", "Banking", "Shopping"];
    let Ok(state) = serde_json::from_slice::<Value>(containers_json) else {
        return Vec::new();
    };
    let all = state["identities"].as_array().into_iter().flatten();
    all.filter(|entry| entry["public"] == true)
        .filter_map(|entry| {
            let text = |name: &str| entry[name].as_str().unwrap_or_default().trim();
            let number = u32::try_from(entry["userContextId"].as_u64()?).ok()?;
            let own = FIRST.get(usize::try_from(number).ok()?.checked_sub(1)?);
            let name = match text("name") {
                "" => own.map_or_else(
                    || say!("browser-container", number = number),
                    |&name| name.to_owned(),
                ),
                name => name.to_owned(),
            };
            Some(Container {
                number,
                name,
                color: text("color").to_owned(),
                icon: text("icon").to_owned(),
            })
        })
        .collect()
}

/// The permissions that the user has given an extension of Firefox, from
/// `extension-preferences.json` in the profile.
pub fn permissions(extension_preferences: &[u8], extension: &str) -> Vec<String> {
    let state = serde_json::from_slice::<Value>(extension_preferences).unwrap_or_default();
    permissions_of(&state[extension])
}

/// The same from `extension-store-permissions/data.safe.bin`, which Firefox
/// Nightly has instead. It is a list of keys and values, each with its length
/// before it, and a value is the same JSON.
pub fn stored_permissions(store: &[u8], extension: &str) -> Vec<String> {
    let key = format!("id-{extension}");
    let at = store
        .windows(key.len())
        .position(|part| part == key.as_bytes());
    // The length of the value, its kind and the length of the text.
    let Some(rest) = at.and_then(|at| store.get(at + key.len() + 17..)) else {
        return Vec::new();
    };
    let mut values = serde_json::Deserializer::from_slice(rest).into_iter::<Value>();
    let value = values.next().and_then(Result::ok).unwrap_or_default();
    permissions_of(&value)
}

fn permissions_of(entry: &Value) -> Vec<String> {
    let all = entry["permissions"].as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// Whether an extension is switched off or gone, from the `extensions.json` of
/// a Firefox profile. One that a developer has loaded until Firefox ends is
/// not in the file.
pub fn is_extension_off(extensions_json: &[u8], extension: &str) -> bool {
    let state = serde_json::from_slice::<Value>(extensions_json).unwrap_or_default();
    let mut all = state["addons"].as_array().into_iter().flatten();
    all.find(|entry| entry["id"] == extension)
        .is_some_and(|entry| entry["active"] == false)
}

/// Puts the containers of each profile behind it. Their names have the one of
/// the profile only when there are several.
pub fn with_containers(
    profiles: Vec<Profile>,
    mut read: impl FnMut(&ProfileId) -> Vec<Container>,
) -> Vec<Profile> {
    let is_one = profiles.len() < 2;
    let mut all = Vec::with_capacity(profiles.len());
    for profile in profiles {
        let containers = read(&profile.id).into_iter().map(|container| Profile {
            id: profile.id.with_container(container.number),
            name: match is_one {
                true => container.name.clone(),
                false => say!(
                    "browser-container-profile",
                    profile = &profile.name,
                    container = &container.name
                ),
            },
            picture: None,
            container: Some(container),
        });
        let containers: Vec<Profile> = containers.collect();
        all.push(profile);
        all.extend(containers);
    }
    all
}

/// The folder of a Firefox browser's data with a database per profile group.
pub const GROUPS: &str = "Profile Groups";

/// One folder or file name, without a way out of its folder.
fn is_plain_name(name: &str) -> bool {
    is_below(name) && !name.contains('/')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::browser;
    use crate::target::Browser;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    /// The name of the entry for an identity without a program.
    fn key(id: &str, platform: Platform) -> Option<&'static str> {
        super::known(&id.into(), Path::new(""), platform).map(|known| known.key.as_str())
    }

    #[test]
    fn the_registry_is_readable_and_names_each_identity_once() {
        assert_eq!(REGISTRY.schema_version, VERSION);
        for platform in Platform::ALL {
            let mut seen = BTreeSet::new();
            for known in &REGISTRY.browsers {
                let mut programs = known.programs.clone();
                if programs.is_empty() || platform != Platform::Windows {
                    programs = vec![String::new()];
                }
                for (id, program) in known.ids(platform).iter().flat_map(|id| {
                    let programs = programs.iter().map(move |program| (id, program));
                    programs.collect::<Vec<_>>()
                }) {
                    let place = format!("{id} {program}").to_lowercase();
                    assert!(seen.insert(place), "{id} is listed twice");
                    let found = entry(&AppId::new(id), Path::new(program), platform);
                    assert_eq!(found.unwrap().0.key, known.key);
                }
            }
        }
        let keys: BTreeSet<&str> = REGISTRY.browsers.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys.len(), REGISTRY.browsers.len());
    }

    /// Adding a browser changes the data and nothing else, so the data has to
    /// say everything.
    #[test]
    fn every_entry_is_complete() {
        for known in &REGISTRY.browsers {
            let key = &known.key;
            let mut is_somewhere = false;
            for platform in Platform::ALL {
                let has_ids = !known.ids(platform).is_empty();
                is_somewhere |= has_ids;
                assert!(
                    has_ids || !known.is_verified(platform),
                    "{key}: evidence for nothing"
                );
                assert!(
                    has_ids || known.data(platform).is_empty(),
                    "{key}: a folder for nothing"
                );
                let can = capabilities(Some(known), platform);
                let needs = has_ids && can.profiles;
                assert!(
                    !needs || !known.data(platform).is_empty(),
                    "{key} has no folder"
                );
                for folder in known.data(platform) {
                    let below = folder.strip_prefix("~/").unwrap_or(folder);
                    assert!(is_below(below), "{key}: {folder}");
                }
            }
            assert!(is_somewhere, "{key} is nowhere");
            for how in [
                &known.verified.macos,
                &known.verified.windows,
                &known.verified.linux,
            ] {
                let says_when = |how: &String| how.contains(" 20") || how.contains("https://");
                assert!(how.as_ref().is_none_or(says_when), "{key}: {how:?}");
            }
            assert!(
                known.origin.as_deref().is_none_or(|it| it == "Browsers"),
                "{key}"
            );
        }
    }

    #[test]
    fn an_entry_that_nobody_has_verified_does_not_count() {
        let mut known: Known = serde_json::from_str(
            r#"{ "key": "new", "family": "chromium", "macos": ["com.example.new"], "linux": ["new"],
                "verified": { "linux": "1.0, 26 December 2026" } }"#,
        )
        .unwrap();
        assert!(known.is_verified(Platform::Linux) && !known.is_verified(Platform::Macos));
        let is_it = |known: &Known, path: &str| {
            known.is(
                &"Firefox-F0DC299D809B9700".into(),
                Path::new(path),
                Platform::Windows,
            )
        };
        known.windows = vec!["Firefox".to_owned()];
        assert!(is_it(&known, r"C:\Program Files\New\new.exe"));
        known.programs = vec!["new.exe".to_owned()];
        assert!(is_it(&known, r"C:\Program Files\New\New.exe"));
        assert!(!is_it(&known, r"C:\Program Files\Zen Browser\zen.exe"));
        assert!(is_it(&known, ""));
    }

    #[test]
    fn browsers_made_from_firefox_are_told_apart_by_their_program() {
        let of = |program: &str| {
            let id = "Firefox-F0DC299D809B9700".into();
            entry_name(&id, Path::new(program), Platform::Windows).map(|entry| entry.key)
        };
        for (program, expected) in [
            (
                r"C:\Program Files\Mozilla Firefox\firefox.exe",
                Some("firefox"),
            ),
            (r"C:\Program Files\Zen Browser\zen.exe", Some("zen")),
            (r"C:\Program Files\Zen Twilight\zen.exe", Some("zen")),
            (r"C:\Program Files\Ablaze Floorp\floorp.exe", Some("floorp")),
            (r"C:\Program Files\Other\other.exe", None),
        ] {
            assert_eq!(of(program).as_deref(), expected, "{program}");
        }
    }

    #[test]
    fn a_file_of_the_user_adds_and_replaces() {
        let content = br#"{ "schema_version": 1, "browsers": [
            { "key": "mine", "family": "firefox", "linux": ["mine"], "data": { "linux": ["~/.mine"] } },
            { "key": "chrome", "family": "chromium", "linux": ["google-chrome"], "profiles": false }
        ] }"#;
        let (browsers, local) = read_local(content).unwrap();
        assert_eq!(local.added, ["mine"]);
        assert_eq!(local.replaced, ["chrome"]);
        assert_eq!(browsers[0].data(Platform::Linux), ["~/.mine"]);
        assert!(read_local(b"[]").is_err());
    }

    #[test]
    fn channels_of_one_browser_are_browsers_of_their_own() {
        assert_eq!(key("com.google.chrome", Platform::Macos), Some("chrome"));
        assert_eq!(
            key("com.google.Chrome.beta", Platform::Macos),
            Some("chrome-beta")
        );
        assert_eq!(
            key("Google Chrome.4NHGW", Platform::Windows),
            Some("chrome")
        );
        assert_eq!(
            key("Google Chrome Beta", Platform::Windows),
            Some("chrome-beta")
        );
        assert_eq!(
            key("Firefox-308046B0AF4A39CB", Platform::Windows),
            Some("firefox")
        );
        for (id, expected) in [
            ("Mozilla.Firefox_n80bbvh6b1yt2!App", Some("firefox")),
            ("Mozilla.MozillaFirefox_jag0gd4e3s9p2!App", Some("firefox")),
            (
                "Mozilla.FirefoxNightly_n80bbvh6b1yt2!App",
                Some("firefox-nightly"),
            ),
            ("Mozilla.Firefox_n80bbvh6b1yt2", None),
            ("Mozilla.FirefoxOther_n80bbvh6b1yt2!App", None),
        ] {
            assert_eq!(key(id, Platform::Windows), expected, "{id}");
        }
        assert_eq!(key("Firefox-", Platform::Windows), None);
        assert_eq!(key("Firefoxy", Platform::Windows), None);
        assert_eq!(key("google-chrome.x", Platform::Linux), None);
        assert_eq!(key("net.kovidgoyal.kitty", Platform::Macos), None);
    }

    #[test]
    fn viareto_and_other_routers_are_no_destination() {
        for id in [
            "com.sindresorhus.velja",
            "Hurl",
            "viareto",
            "com.stokaro.viareto",
        ] {
            assert!(is_router(&id.into()), "{id}");
        }
        assert!(!is_router(&"com.google.Chrome".into()));
    }

    #[test]
    fn capabilities_follow_the_family_and_the_entry() {
        let of =
            |id: &str, platform| capabilities(known(&id.into(), Path::new(""), platform), platform);
        let chrome = of("com.google.Chrome", Platform::Macos);
        assert!(chrome.profiles && chrome.private_window && chrome.new_window);
        assert!(!chrome.background);
        assert!(of("Google Chrome", Platform::Windows).background);
        let opera = of("com.operasoftware.Opera", Platform::Macos);
        assert!(!opera.profiles && opera.private_window);
        let safari = of("com.apple.Safari", Platform::Macos);
        assert!(safari.background && !safari.private_window && !safari.new_window);
        let other = of("net.kovidgoyal.kitty", Platform::Macos);
        assert!(other.background && !other.profiles && !other.private_window);
    }

    #[test]
    fn each_family_gets_its_own_switches() {
        let links: Vec<Link> = ["https://a.example/?x=1 2", "https://b.example/"]
            .map(|link| Link::parse(link).unwrap())
            .to_vec();
        let window = OpenOptions {
            new_window: true,
            ..OpenOptions::default()
        };
        let plain = OpenOptions::default();
        let arguments = |place: &Place, links: &[Link], options| {
            super::arguments(place, links, options, Platform::Macos)
        };
        let place = |id: &str, family, profile: Option<&str>| Place::Browser {
            browser: Browser {
                data: Some("/data".into()),
                ..browser(id, "B", family)
            },
            profile: profile.map(ProfileId::new),
        };
        let private = |id: &str, family| Place::Private {
            browser: browser(id, "B", family),
        };
        let (a, b) = (links[0].as_str(), links[1].as_str());

        let chrome = place("com.google.Chrome", Family::Chromium, Some("Profile 1"));
        assert_eq!(
            arguments(&chrome, &links, &plain),
            ["--profile-directory=Profile 1", a, b]
        );
        assert_eq!(
            arguments(&chrome, &links[..1], &window),
            ["--profile-directory=Profile 1", "--new-window", a]
        );
        let chrome = private("com.google.Chrome", Family::Chromium);
        assert_eq!(arguments(&chrome, &links[..1], &window), ["--incognito", a]);
        let edge = private("com.microsoft.edgemac", Family::Chromium);
        assert_eq!(arguments(&edge, &[], &plain), ["--inprivate"]);

        let firefox = place("org.mozilla.firefox", Family::Firefox, Some("Profiles/x"));
        // With the separators of the system the test runs on.
        let folder: PathBuf = ["/data", "Profiles", "x"].iter().collect();
        assert_eq!(
            arguments(&firefox, &links, &plain),
            ["--profile", folder.to_str().unwrap(), a, b]
        );
        let firefox = place("org.mozilla.firefox", Family::Firefox, None);
        assert_eq!(
            arguments(&firefox, &links, &window),
            ["--new-window", a, "--new-window", b]
        );
        let firefox = private("org.mozilla.firefox", Family::Firefox);
        assert_eq!(
            arguments(&firefox, &links, &window),
            ["--private-window", a, "--private-window", b]
        );
        assert_eq!(arguments(&firefox, &[], &plain), ["--private-window"]);

        let safari = place("com.apple.Safari", Family::Safari, None);
        assert_eq!(arguments(&safari, &links, &window), [a, b]);
    }

    #[test]
    fn a_browser_gets_the_arguments_of_the_user_as_they_are() {
        let links: Vec<Link> = ["https://a.example/?q='$(id)'&x=`id`", "https://b.example/"]
            .map(|link| Link::parse(link).unwrap())
            .to_vec();
        let (a, b) = (links[0].as_str(), links[1].as_str());
        let place = |id: &str, family, profile: Option<&str>| Place::Browser {
            browser: browser(id, "B", family),
            profile: profile.map(ProfileId::new),
        };
        let options = |app_window, arguments: &[&str]| OpenOptions {
            app_window,
            arguments: arguments.iter().map(|&it| it.to_owned()).collect(),
            ..OpenOptions::default()
        };
        let chrome = place("com.google.Chrome", Family::Chromium, Some("Default"));
        let own = "--profile-directory=Default";
        let starts =
            |place, links, options: OpenOptions| launches(place, links, &options, Platform::Macos);

        // One start for all links, which come last.
        let odd = r#"--lang=a b "c" \ ; $HOME"#;
        assert_eq!(
            starts(&chrome, &links, options(false, &[odd, "--mute-audio"])),
            [vec![own, odd, "--mute-audio", a, b]]
        );
        // A window of its own for each link.
        let (app_a, app_b) = (format!("--app={a}"), format!("--app={b}"));
        assert_eq!(
            starts(&chrome, &links, options(true, &["--mute-audio"])),
            [
                vec![own, "--mute-audio", &app_a],
                vec![own, "--mute-audio", &app_b]
            ]
        );
        // Where the user wants the link, and nowhere else.
        let kiosk = options(false, &["--kiosk", "--app={link}", "--last"]);
        assert_eq!(
            starts(&chrome, &links, kiosk.clone()),
            [
                vec![own, "--kiosk", &app_a, "--last"],
                vec![own, "--kiosk", &app_b, "--last"]
            ]
        );
        // Without a link nothing takes its place.
        assert_eq!(
            starts(&chrome, &[], kiosk),
            [vec![own, "--kiosk", "--last"]]
        );

        let firefox = place("org.mozilla.firefox", Family::Firefox, None);
        assert_eq!(
            starts(&firefox, &links, options(false, &["--search", "{link}"])),
            [vec!["--search", a], vec!["--search", b]]
        );
        // An address cannot bring a place for itself along.
        let nested = [Link::parse("https://a.example/{link}").unwrap()];
        let all = starts(&chrome, &nested, options(false, &["--app={link}"]));
        assert_eq!(all[0].len(), 2);
    }

    #[test]
    fn an_app_window_needs_a_browser_that_opens_one() {
        let of =
            |id: &str, platform| capabilities(known(&id.into(), Path::new(""), platform), platform);
        for id in [
            "com.google.Chrome",
            "com.microsoft.edgemac",
            "com.brave.Browser",
        ] {
            assert!(of(id, Platform::Macos).app_window, "{id}");
        }
        for id in [
            "com.operasoftware.Opera",
            "com.naver.Whale",
            "org.mozilla.firefox",
            "com.apple.Safari",
        ] {
            assert!(!of(id, Platform::Macos).app_window, "{id}");
        }
        assert!(of("org.mozilla.firefox", Platform::Macos).arguments);
        assert!(!of("com.apple.Safari", Platform::Macos).arguments);
    }

    #[test]
    fn a_web_app_starts_with_a_profile_that_has_it() {
        let find = |shims: &str| {
            let state = format!(r#"{{ "app_shims": {{ "abc": {shims} }} }}"#);
            profile_of_web_app(state.as_bytes(), "abc").map(|id| id.to_string())
        };
        let two = r#"{ "installed_profiles": ["Default", "Profile 2"], "last_active_profiles": ["Gone", "Profile 2"] }"#;
        assert_eq!(find(two).unwrap(), "Profile 2");
        let first =
            r#"{ "installed_profiles": ["Profile 1", "Default"], "last_active_profiles": [] }"#;
        assert_eq!(find(first).unwrap(), "Profile 1");
        for nothing in [
            "null",
            "{}",
            r#"{ "installed_profiles": [] }"#,
            r#"{ "installed_profiles": ["../Other", 3], "last_active_profiles": ["../Other"] }"#,
        ] {
            assert_eq!(find(nothing), None, "{nothing}");
        }
        assert_eq!(profile_of_web_app(b"no JSON", "abc"), None);
    }

    #[test]
    fn chromium_profiles_are_read_tolerantly_and_in_the_users_order() {
        let state = br#"{
            "other": 1,
            "profile": {
                "profiles_order": ["Profile 2", "Default"],
                "info_cache": {
                    "Default": { "name": "Home", "gaia_picture_file_name": "Google Profile Picture.png" },
                    "Profile 10": { "name": " " },
                    "Profile 2": { "name": "Work", "gaia_picture_file_name": "../../x.png", "new": {} },
                    "Profile 3": null,
                    "../outside": { "name": "Bad" },
                    "": {}
                }
            }
        }"#;
        let profiles = chromium_profiles(state, Path::new("/data"));
        let names: Vec<(&str, &str)> = profiles
            .iter()
            .map(|profile| (profile.id.as_str(), profile.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Profile 2", "Work"),
                ("Default", "Home"),
                ("Profile 3", "Profile 3"),
                ("Profile 10", "Profile 10"),
            ]
        );
        assert_eq!(profiles[0].picture, None);
        assert_eq!(
            profiles[1].picture.as_deref(),
            Some(Path::new("/data/Default/Google Profile Picture.png"))
        );
        for broken in ["", "[]", "{", r#"{"profile":3}"#] {
            assert!(chromium_profiles(broken.as_bytes(), Path::new("/data")).is_empty());
        }
    }

    #[test]
    fn firefox_profiles_keep_their_identity_through_a_rename() {
        let ini = "[Install4F96D1932A9F858E]\nDefault=Profiles/a.default\nLocked=1\n\n\
                   [Profile1]\nName=Work\nIsRelative=1\nPath=Profiles/b.work\n\n\
                   [Profile0]\r\nName=default-release\r\nIsRelative=1\r\nPath=Profiles/a.default\r\nDefault=1\r\nStoreID=13d360c2\r\n\
                   [Profile2]\nName=Elsewhere\nIsRelative=0\nPath=/mnt/profile\n\
                   [Profile3]\nName=Bad\nIsRelative=1\nPath=../../etc\n\
                   [Profile4]\nName=No path\n\
                   [Profile5]\nPath=Profiles/c\nStoreID=../x\n\
                   [General]\nPath=Profiles/no\nVersion=2\n";
        let profiles = firefox_profiles(ini);
        let found: Vec<(&str, &str, Option<&str>)> = profiles
            .iter()
            .map(|listed| {
                (
                    listed.profile.id.as_str(),
                    listed.profile.name.as_str(),
                    listed.group.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("Profiles/a.default", "default-release", Some("13d360c2")),
                ("Profiles/b.work", "Work", None),
                ("Profiles/c", "Profiles/c", None),
            ]
        );
        let renamed = firefox_profiles(&ini.replace("Name=Work", "Name=Job"));
        assert_eq!(renamed[1].profile.id, profiles[1].profile.id);
        assert_eq!(renamed[1].profile.name, "Job");
        assert!(firefox_profiles("").is_empty());
    }

    #[test]
    fn a_group_takes_the_place_of_the_profile_that_stands_for_it() {
        let ini = "[Profile0]\nName=default-release\nPath=Profiles/a\nStoreID=g\n\
                   [Profile1]\nName=Old\nPath=Profiles/b\n\
                   [Profile2]\nName=Gone\nPath=Profiles/c\nStoreID=lost\n";
        let member = |path: &str, name: &str, avatar: &str| Member {
            path: path.to_owned(),
            name: name.to_owned(),
            avatar: avatar.to_owned(),
        };
        let profiles = with_groups(firefox_profiles(ini), Path::new("/data"), |group| {
            if group != "g" {
                return Vec::new();
            }
            vec![
                member("Profiles/a", "Home", "../../secret"),
                member("Profiles\\d", " Work ", "0b7f-picture"),
                member("../outside", "Bad", "star"),
                member("Profiles/b", "Moved into the group", "star"),
            ]
        });
        let names: Vec<(&str, &str)> = profiles
            .iter()
            .map(|profile| (profile.id.as_str(), profile.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Profiles/a", "Home"),
                ("Profiles/d", "Work"),
                ("Profiles/b", "Moved into the group"),
                ("Profiles/c", "Gone"),
            ]
        );
        assert_eq!(profiles[0].picture, None);
        assert_eq!(
            profiles[1].picture.as_deref(),
            Some(Path::new("/data/Profile Groups/avatars/0b7f-picture"))
        );
    }

    /// From Firefox 153 ESR and Firefox 162, with containers of a user.
    #[test]
    fn the_containers_of_both_formats_are_read() {
        let old = br#"{"version":6,"lastUserContextId":6,"identities":[
            {"icon":"fingerprint","color":"blue","l10nId":"user-context-personal","public":true,"userContextId":1},
            {"icon":"briefcase","color":"orange","name":"Office","public":true,"userContextId":2},
            {"public":false,"icon":"","color":"","name":"userContextIdInternal.thumbnail","accessKey":"","userContextId":5},
            {"userContextId":6,"public":true,"icon":"cart","color":"turquoise","name":" Shops "}]}"#;
        let new = br#"{"version":9,"lastUserContextId":6,"identities":[
            {"userContextId":1,"public":true,"icon":"fingerprint","color":"blue"},
            {"userContextId":2,"public":true,"icon":"briefcase","color":"orange","name":"Office"},
            {"userContextId":4294967295,"public":false,"icon":"","color":"","name":"userContextIdInternal.webextStorageLocal"},
            {"userContextId":6,"public":true,"icon":"cart","color":"cyan","name":"Shops"},
            {"userContextId":7,"public":true},
            {"userContextId":-1,"public":true}],"siteAssociations":{}}"#;
        let read = |file: &[u8]| -> Vec<(u32, String, [u8; 3])> {
            let all = containers(file).into_iter();
            all.map(|it| (it.number, it.name.clone(), it.rgb()))
                .collect()
        };
        let known = [
            (1, "Personal".to_owned(), [0x37, 0xad, 0xff]),
            (2, "Office".to_owned(), [0xff, 0x9f, 0x00]),
            (6, "Shops".to_owned(), [0x00, 0xc7, 0x9a]),
        ];
        assert_eq!(read(old), known);
        let new = read(new);
        assert_eq!(new[..3], known);
        assert_eq!(new[3].1, "Container 7");
        assert_eq!(new.len(), 4);
        for broken in [&b""[..], b"[]", b"{", br#"{"identities":[1]}"#] {
            assert_eq!(containers(broken), []);
        }
    }

    #[test]
    fn what_the_user_has_allowed_an_extension_is_read() {
        let file = br#"{"newtab@mozilla.org":{"permissions":["internal:x"],"origins":[]},
            "a@b.example":{"permissions":["cookies","nativeMessaging"],"origins":[],"data_collection":[]}}"#;
        assert_eq!(
            permissions(file, "a@b.example"),
            ["cookies", "nativeMessaging"]
        );
        assert!(permissions(file, "b.example").is_empty());
        assert!(permissions(b"", "a@b.example").is_empty());

        // As Firefox Nightly 164 writes it.
        let mut store = Vec::new();
        for (key, value) in [
            ("id-newtab@mozilla.org", r#"{"permissions":["internal:x"]}"#),
            (
                "id-a@b.example",
                r#"{"permissions":["cookies"],"origins":[]}"#,
            ),
        ] {
            store.extend((key.len() as u64).to_le_bytes());
            store.extend(key.bytes());
            store.extend((value.len() as u64 + 9).to_le_bytes());
            store.push(7);
            store.extend((value.len() as u64).to_le_bytes());
            store.extend(value.bytes());
        }
        assert_eq!(stored_permissions(&store, "a@b.example"), ["cookies"]);
        assert!(stored_permissions(&store, "c@b.example").is_empty());
        store.truncate(store.len() - 5);
        assert!(stored_permissions(&store, "a@b.example").is_empty());

        let addons =
            br#"{"addons":[{"id":"a@b.example","active":false},{"id":"c","active":true}]}"#;
        assert!(is_extension_off(addons, "a@b.example"));
        assert!(!is_extension_off(addons, "c") && !is_extension_off(addons, "gone"));
    }

    #[test]
    fn a_container_has_the_name_of_its_profile_only_among_several() {
        let work = Container {
            number: 2,
            name: "Work".to_owned(),
            color: "orange".to_owned(),
            icon: "briefcase".to_owned(),
        };
        let profile = crate::ports::fake::profile;
        let read = |id: &ProfileId| match id.as_str() {
            "a" => vec![work.clone()],
            _ => Vec::new(),
        };
        let names = |profiles| -> Vec<(String, String)> {
            let all = with_containers(profiles, read).into_iter();
            all.map(|it| (it.id.to_string(), it.name)).collect()
        };
        let is = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        assert_eq!(
            names(vec![profile("a", "default")]),
            [is("a", "default"), is("a#container=2", "Work")]
        );
        assert_eq!(
            names(vec![profile("a", "Home"), profile("b", "Other")]),
            [
                is("a", "Home"),
                is("a#container=2", "Home, Work"),
                is("b", "Other")
            ]
        );
    }

    #[test]
    fn every_browser_with_profiles_has_a_data_folder_that_stays_in_its_place() {
        for known in &REGISTRY.browsers {
            for platform in Platform::ALL {
                let offers = capabilities(Some(known), platform).profiles;
                let folders = known.data(platform);
                assert_eq!(
                    offers && !known.ids(platform).is_empty(),
                    !folders.is_empty(),
                    "{} on {}",
                    known.key,
                    platform.name()
                );
                for folder in folders {
                    let below = folder.strip_prefix("~/").unwrap_or(folder);
                    assert!(is_below(below), "{folder}");
                    assert!(platform == Platform::Linux || below == folder, "{folder}");
                }
            }
        }
    }
}
