//! The steps from an app the system names to a browser in the list. The same
//! on every platform.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use viareto_core::browsers::{self, Known};
use viareto_core::feature::Platform;
use viareto_core::target::{AppId, Browser, Capabilities};

use crate::hosts::Hosts;
use crate::profiles::{self, DataFolder, Installed};

/// An app that handles web links, as the system describes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Found {
    pub id: AppId,
    pub name: String,
    pub path: PathBuf,
    /// The folder the program is installed in.
    pub program: Option<PathBuf>,
    /// The app declares what browsers declare, beyond web links.
    pub is_browser: bool,
    /// The app declares the files of Chromium that name a profile beside a
    /// link. The system gives such a file to no other app.
    pub declares_shortcuts: bool,
}

/// The list of browsers: without link routers, each identity once, by name.
/// Of two copies the first one stays. `data` turns an entry of the registry
/// of browsers into the folders the browser may keep its data in.
pub fn list(
    found: Vec<Found>,
    platform: Platform,
    can_pass_arguments: bool,
    data: &dyn Fn(&Found, &Known) -> Vec<DataFolder>,
) -> Vec<Browser> {
    let mut seen = HashSet::new();
    let (mut listed, installed): (Vec<Browser>, Vec<Installed>) = found
        .into_iter()
        .filter(|found| !browsers::is_router(&found.id))
        .filter(|found| seen.insert(found.id.as_str().to_lowercase()))
        .map(|found| {
            let known = browsers::known(&found.id, &found.path, platform);
            let entry = browsers::entry_name(&found.id, &found.path, platform);
            let mut capabilities = browsers::capabilities(known, platform);
            if !can_pass_arguments {
                // A file can name the profile instead of an argument.
                let takes_file =
                    found.declares_shortcuts && known.is_some_and(Known::takes_profile_file);
                capabilities = Capabilities {
                    profiles: capabilities.profiles && takes_file,
                    private_window: false,
                    new_window: false,
                    app_window: false,
                    arguments: false,
                    ..capabilities
                };
            }
            let profiles = known
                .filter(|_| capabilities.profiles)
                .map(|known| profiles::read(known, data(&found, known)))
                .unwrap_or_default();
            let browser = Browser {
                family: known.map_or(viareto_core::target::Family::Other, |known| known.family),
                is_browser: found.is_browser || entry.is_some(),
                entry,
                id: found.id,
                name: found.name,
                capabilities,
                path: found.path,
                profiles: profiles.list,
                data: profiles.data.as_ref().map(|folder| folder.inside.clone()),
                profiles_unknown: profiles.unknown,
                closed_containers: false,
            };
            let installed = Installed {
                program: found.program,
                data: profiles.data.map(|folder| folder.path),
            };
            (browser, installed)
        })
        .unzip();
    profiles::separate(&mut listed, &installed);
    let hosts = Hosts::new(Path::new(""));
    profiles::add_containers(&mut listed, &installed, &|browser| hosts.is_there(browser));
    listed.sort_by_cached_key(|browser| (browser.name.to_lowercase(), browser.id.to_string()));
    listed
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::target::Family;

    fn found(id: &str, name: &str, is_browser: bool) -> Found {
        Found {
            id: id.into(),
            name: name.to_owned(),
            path: PathBuf::from(format!("/{name}")),
            program: None,
            is_browser,
            declares_shortcuts: false,
        }
    }

    #[test]
    fn routers_and_second_copies_are_left_out() {
        let apps = vec![
            found("org.mozilla.firefox", "Firefox", true),
            found("com.sindresorhus.Velja", "Velja", true),
            found("com.stokaro.viareto", "Viareto", true),
            found("ORG.mozilla.Firefox", "Old Firefox", true),
            found("net.kovidgoyal.kitty", "kitty", false),
            found("com.google.Chrome", "Chrome", false),
        ];
        let listed = list(apps, Platform::Macos, true, &|_, _| Vec::new());
        let seen: Vec<_> = listed
            .iter()
            .map(|browser| (browser.name.as_str(), browser.family, browser.is_browser))
            .collect();
        assert_eq!(
            seen,
            [
                ("Chrome", Family::Chromium, true),
                ("Firefox", Family::Firefox, true),
                ("kitty", Family::Other, false),
            ]
        );
        assert!(listed[0].capabilities.private_window);
    }

    /// The format of the files belongs to the family, so one of its fixtures
    /// stands for the data of each browser.
    #[test]
    fn each_verified_browser_shows_its_profiles() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for platform in Platform::ALL {
            for entry in browsers::verified(platform) {
                let can = browsers::capabilities(Some(entry), platform);
                for id in entry.ids(platform) {
                    let mut app = found(id, &entry.key, false);
                    if let Some(program) = entry.programs().first() {
                        app.path = PathBuf::from(program);
                    }
                    let listed = list(vec![app], platform, true, &|_, known| {
                        assert_eq!(known.key, entry.key);
                        let name = match known.family {
                            Family::Firefox => "firefox-153",
                            _ => "chromium-156",
                        };
                        vec![fixtures.join(name).into()]
                    });
                    let browser = &listed[0];
                    assert!(browser.is_browser, "{id}");
                    assert_eq!(browser.family, entry.family, "{id}");
                    assert_eq!(browser.profiles.is_empty(), !can.profiles, "{id}");
                    let name = browser.entry.as_ref().unwrap();
                    assert!(name.verified && name.key == entry.key, "{id}");
                }
            }
        }
    }

    #[test]
    fn the_sandbox_explains_why_profiles_are_unavailable() {
        use viareto_core::{choice, text};
        let browsers = list(
            vec![
                found("org.mozilla.firefox", "Firefox", true),
                found("com.google.Chrome", "Chrome", true),
                found("com.apple.Safari", "Safari", true),
            ],
            Platform::Macos,
            false,
            &|_, _| panic!("the sandbox cannot open a profile"),
        );
        assert_eq!(browsers.len(), 3);
        for browser in browsers {
            assert!(browser.profiles.is_empty() && browser.data.is_none());
            let why = || choice::why_no_profiles(&browser).unwrap();
            let en = text::english(why);
            let ru = text::speaking(text::best(["ru"]), why);
            if browser.family == Family::Safari {
                assert!(en.contains("menu") && ru.to_lowercase().contains("меню"));
            } else {
                assert!(
                    en.contains("This edition") && en.contains(&browser.name),
                    "{en}"
                );
                assert!(
                    ru.contains("В этой версии") && ru.contains(&browser.name),
                    "{ru}"
                );
                let mut untested = browser.clone();
                untested.capabilities.arguments = true;
                let why = text::english(|| choice::why_no_profiles(&untested).unwrap());
                assert!(why.contains("untested"), "{why}");
            }
        }
    }

    #[test]
    fn a_browser_that_takes_the_profile_from_a_file_needs_no_arguments() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chromium-156");
        let mut chrome = found("com.google.Chrome", "Chrome", true);
        chrome.declares_shortcuts = true;
        // Edge declares the file and downloads it.
        let mut edge = found("com.microsoft.edgemac", "Edge", true);
        edge.declares_shortcuts = true;
        // A version of Brave from before 2024 would not get it.
        let brave = found("com.brave.Browser", "Old Brave", true);
        let apps = vec![chrome, edge, brave];
        let listed = list(apps, Platform::Macos, false, &|_, known| {
            assert_eq!(known.key, "chrome");
            vec![fixture.clone().into()]
        });
        assert!(listed[0].capabilities.profiles && !listed[0].profiles.is_empty());
        assert!(!listed[1].capabilities.profiles && !listed[2].capabilities.profiles);
        for browser in listed {
            let can = browser.capabilities;
            assert!(!can.private_window && !can.new_window && !can.app_window && !can.arguments);
        }
    }

    #[test]
    fn an_edition_that_cannot_pass_arguments_offers_no_option_that_needs_them() {
        let listed = list(
            vec![found("org.mozilla.firefox", "Firefox", true)],
            Platform::Macos,
            false,
            &|_, _| panic!("no file is read for profiles that cannot be used"),
        );
        let capabilities = listed[0].capabilities;
        assert!(!capabilities.profiles && !capabilities.private_window && !capabilities.new_window);
        assert!(!capabilities.app_window && !capabilities.arguments);
        assert!(capabilities.background);
    }
}
