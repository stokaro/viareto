//! Finds the browser that another router means.

use std::path::Path;

use super::Here;
use crate::browsers;
use crate::feature::Platform;
use crate::target::{AppId, AppTarget, Browser, BrowserTarget, Extra, Family, ProfileId, Target};

/// What a file says about a destination.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// The identity, the name or the program of the browser.
    pub browser: String,
    /// The name of a profile, or its folder.
    pub profile: Option<String>,
    /// The name of a container of Firefox.
    pub container: Option<String>,
    pub private: bool,
    /// Arguments for the program that Viareto does not pass on.
    pub arguments: Vec<String>,
    pub new_window: bool,
}

pub struct Found {
    pub target: Target,
    pub name: String,
    /// Whether a rule with it can be switched on.
    pub is_here: bool,
    pub note: Option<String>,
}

impl Wanted {
    pub fn new(browser: &str) -> Wanted {
        Wanted {
            browser: browser.trim().to_owned(),
            ..Wanted::default()
        }
    }

    /// Takes the arguments that stand for something Viareto has.
    pub fn take(&mut self, arguments: impl IntoIterator<Item = String>) {
        for argument in arguments {
            match argument.as_str() {
                "--new-window" | "-new-window" => self.new_window = true,
                "--incognito" | "-incognito" | "--inprivate" | "-inprivate" | "--private"
                | "-private" | "--private-window" | "-private-window" => self.private = true,
                _ => match argument.strip_prefix("--profile-directory=") {
                    Some(folder) => {
                        self.profile = Some(folder.trim_matches(['"', '\'']).to_owned());
                    }
                    None => self.arguments.push(argument),
                },
            }
        }
    }

    pub fn find(&self, here: Here<'_>) -> Found {
        let mut found = match self.installed(here) {
            Some(browser) => self.place_in(browser),
            None => self.elsewhere(here),
        };
        if !self.arguments.is_empty() {
            found.is_here = false;
            let note = format!(
                "The browser got “{}” there, and a rule of Viareto passes no arguments.",
                self.arguments.join(" ")
            );
            found.note = Some(match found.note {
                Some(first) => format!("{first} {note}"),
                None => note,
            });
        }
        found
    }

    fn installed<'a>(&self, here: Here<'a>) -> Option<&'a Browser> {
        let text = self.browser.as_str();
        let same = |one: &str, two: &str| one.eq_ignore_ascii_case(two);
        let mut all = here.browsers.iter();
        let exact = all.find(|browser| {
            let path = browser.path.to_string_lossy();
            same(browser.id.as_str(), text)
                || same(&browser.name, text)
                || same(&path, text)
                // The program inside of an application of macOS.
                || path.ends_with(".app") && text.starts_with(&format!("{path}/"))
        });
        let mut keys = keys_of(text);
        exact
            .or_else(|| {
                let mut all = here.browsers.iter();
                all.find(|browser| plain(&browser.name) == plain(text))
            })
            .or_else(|| {
                keys.find_map(|key| {
                    let mut all = here.browsers.iter();
                    all.find(|it| it.entry.as_ref().is_some_and(|entry| entry.key == key))
                })
            })
    }

    fn place_in(&self, browser: &Browser) -> Found {
        let label = Some(browser.name.clone());
        let extra = Extra::new();
        if self.private {
            let can = browser.capabilities.private_window;
            return Found {
                target: Target::Private(AppTarget {
                    app: browser.id.clone(),
                    workspace: None,
                    label,
                    extra,
                }),
                name: format!("{} (private window)", browser.name),
                is_here: can,
                note: (!can)
                    .then(|| format!("Viareto cannot open a private window of {}.", browser.name)),
            };
        }
        let profile = self
            .profile
            .as_deref()
            .map(|text| profile_of(browser, text));
        let (mut profile, mut note) = match profile {
            None => (None, None),
            Some(Ok(id)) => (id, None),
            Some(Err(text)) => (
                Some(ProfileId::new(text.as_str())),
                Some(format!("{} has no profile “{text}” here.", browser.name)),
            ),
        };
        if let (Some(name), None) = (&self.container, &note) {
            match container_of(browser, profile.as_ref(), name) {
                Some(id) => profile = Some(id),
                None => {
                    note = Some(format!(
                        "Viareto cannot open the container “{name}” of {} here. It needs the \
                         browser extension for that.",
                        browser.name
                    ));
                }
            }
        }
        let mut name = browser.name.clone();
        if let Some(id) = &profile {
            let known = browser.profile(id).map(|profile| profile.name.as_str());
            name = format!("{name} ({})", known.unwrap_or(id.as_str()));
        }
        Found {
            target: Target::Browser(BrowserTarget {
                browser: browser.id.clone(),
                profile,
                label,
                extra,
            }),
            name,
            is_here: note.is_none(),
            note,
        }
    }

    /// An app that is no browser, or something that is not installed.
    fn elsewhere(&self, here: Here<'_>) -> Found {
        let text = self.browser.as_str();
        let path = Path::new(text);
        let app = if path.is_absolute() {
            here.catalog.app_at(path)
        } else {
            let folders: &[&str] = match here.platform {
                Platform::Macos => &["/Applications", "/System/Applications"],
                Platform::Windows | Platform::Linux => &[],
            };
            let named = folders.iter().map(|folder| format!("{folder}/{text}.app"));
            let mut named = named.filter_map(|file| here.catalog.app_at(Path::new(&file)));
            here.catalog.app(&AppId::new(text)).or_else(|| named.next())
        };
        if let Some(app) = app {
            return Found {
                name: app.name.clone(),
                target: Target::App(AppTarget {
                    app: app.id,
                    workspace: None,
                    label: Some(app.name),
                    extra: Extra::new(),
                }),
                is_here: true,
                note: None,
            };
        }
        // The browser can be installed later. Then it has the identity of this
        // platform and not the one of the file.
        let id = keys_of(text).find_map(|key| {
            let known = browsers::verified(here.platform).find(|known| known.key == key)?;
            known.ids(here.platform).first().cloned()
        });
        let browser = AppId::new(id.unwrap_or_else(|| text.to_owned()));
        let label = Some(text.to_owned());
        let extra = Extra::new();
        let target = if self.private {
            Target::Private(AppTarget {
                app: browser,
                workspace: None,
                label,
                extra,
            })
        } else {
            Target::Browser(BrowserTarget {
                browser,
                profile: self.profile.as_deref().map(ProfileId::new),
                label,
                extra,
            })
        };
        Found {
            target,
            name: text.to_owned(),
            is_here: false,
            note: Some(format!("“{text}” is not on this computer.")),
        }
    }
}

/// The profile with this folder or this name. Nothing stands for the one that
/// the browser takes itself.
fn profile_of(browser: &Browser, text: &str) -> Result<Option<ProfileId>, String> {
    let mut profiles = browser.profiles.iter();
    let by_id = ProfileId::new(text);
    if browser.takes_profile(&by_id) {
        return Ok(Some(by_id));
    }
    // Chromium has made no profile before its first start, and begins with
    // this one.
    if browser.family == Family::Chromium && browser.profiles.is_empty() && text == "Default" {
        return Ok(None);
    }
    let is_it = |profile: &&crate::target::Profile| {
        let folder = browser.data.as_ref();
        let folder = folder.map(|data| data.join(profile.id.as_str()));
        profile.name.eq_ignore_ascii_case(text) || folder.is_some_and(|it| it == Path::new(text))
    };
    let found = profiles.find(is_it).map(|profile| profile.id.clone());
    found.map(Some).ok_or_else(|| text.to_owned())
}

/// The container with this name in the profile, or in the first one that has
/// it.
fn container_of(browser: &Browser, profile: Option<&ProfileId>, name: &str) -> Option<ProfileId> {
    let mut all = browser.profiles.iter();
    let found = all.find(|one| {
        let is_called = |it: &crate::target::Container| it.name.eq_ignore_ascii_case(name);
        one.container.as_ref().is_some_and(is_called)
            && profile.is_none_or(|profile| one.id.itself() == *profile)
    });
    found.map(|one| one.id.clone())
}

/// A name without the words that differ between systems and lists.
fn plain(name: &str) -> String {
    let name = name.to_lowercase();
    let name = name.strip_prefix("mozilla ").unwrap_or(&name);
    let name = name.strip_suffix(" browser").unwrap_or(name);
    name.strip_suffix(" stable").unwrap_or(name).to_owned()
}

/// The entries of the list of browsers that the text can name, by an identity
/// on any platform or by a program.
fn keys_of(text: &str) -> impl Iterator<Item = &'static str> {
    let file = text.rsplit(['/', '\\']).next().unwrap_or_default();
    let file = file.to_lowercase();
    let file = file.strip_suffix(".exe").unwrap_or(&file);
    let file = file.strip_suffix("-stable").unwrap_or(file).to_owned();
    let text = text.to_owned();
    let platforms = Platform::ALL.into_iter();
    platforms
        .flat_map(browsers::verified)
        .filter_map(move |known| {
            let is_it = Platform::ALL.into_iter().any(|platform| {
                let mut ids = known.ids(platform).iter();
                ids.any(|id| {
                    let id = id.as_str();
                    id.eq_ignore_ascii_case(&text)
                        || id.eq_ignore_ascii_case(&file)
                        || plain(id) == plain(&text)
                })
            });
            is_it.then_some(known.key.as_str())
        })
}
