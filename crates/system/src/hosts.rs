//! The files that tell a browser which program answers the extension.
//!
//! A browser starts a program for an extension only when a file in a certain
//! place names both. Every family has places of its own, and Windows has them
//! in the registry.
//! <https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging>,
//! <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests>

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;
use viareto_core::browsers;
use viareto_core::feature::Platform;
use viareto_core::ports::{PageHosts, PortError};
use viareto_core::target::{Browser, Family};

/// The name that the extension calls.
pub const NAME: &str = "com.stokaro.viareto";

/// The identity of the extension in Firefox.
pub const FIREFOX: &str = "extension@viareto.stokaro.com";

/// The identities in Chromium browsers. The first one comes from the key in
/// `extensions/browser/manifest.json`, for a copy that a developer loads. A
/// store gives another one, which has to be added here.
pub const CHROMIUM: [&str; 1] = ["bcecibbjfdiffgfcenbmiabibblakhfh"];

/// The files for the browsers of this user.
pub struct Hosts {
    /// The program that answers, which is `viareto-cli`.
    program: PathBuf,
    /// The home folder, or a folder that stands in for it in a test.
    home: PathBuf,
    /// The folder for configuration on Linux, and the local application data
    /// on Windows.
    config: PathBuf,
    /// A program that is only tried leaves the registry of the user alone.
    is_trial: bool,
}

impl Hosts {
    /// `program` is any program of Viareto. The one that answers is beside it.
    pub fn new(program: &Path) -> Hosts {
        let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let trial =
            variable(crate::store::FOLDER_VARIABLE).filter(|name| !name.as_os_str().is_empty());
        let is_trial = trial.is_some();
        let home = trial.or_else(std::env::home_dir).unwrap_or_default();
        let config = if cfg!(windows) && !is_trial {
            variable("LOCALAPPDATA").unwrap_or_default()
        } else {
            let config = variable("XDG_CONFIG_HOME").filter(|folder| folder.is_absolute());
            let config = config.filter(|_| !is_trial);
            config.unwrap_or_else(|| home.join(".config"))
        };
        let name = format!("viareto-cli{}", std::env::consts::EXE_SUFFIX);
        Hosts {
            program: program.with_file_name(name),
            home,
            config,
            is_trial,
        }
    }

    /// Where the file for this browser belongs, or why there is no such place.
    fn place(&self, browser: &Browser) -> Result<PathBuf, String> {
        let path = browser.path.to_string_lossy();
        for (part, name) in [("/flatpak/", "Flatpak"), ("/snapd/", "Snap")] {
            if cfg!(target_os = "linux") && path.contains(part) {
                return Err(viareto_core::say!("host-sandbox", name = name));
            }
        }
        if cfg!(windows) {
            let name = match browser.family {
                Family::Firefox => "firefox.json",
                _ => "chromium.json",
            };
            return Ok(self.config.join("Viareto").join("hosts").join(name));
        }
        let file = format!("{NAME}.json");
        let support = self.home.join("Library/Application Support");
        if browser.family == Family::Firefox {
            return Ok(if cfg!(target_os = "macos") {
                support.join("Mozilla/NativeMessagingHosts").join(file)
            } else {
                self.home.join(".mozilla/native-messaging-hosts").join(file)
            });
        }
        let platform = crate::host().ok_or(viareto_core::word!("system-unsupported"))?;
        let known = browsers::known(&browser.id, &browser.path, platform);
        let folder = known.and_then(|known| known.data(platform).first());
        let folder = folder.ok_or(viareto_core::word!("host-no-folder"))?;
        let base = if cfg!(target_os = "macos") {
            support
        } else {
            self.config.clone()
        };
        Ok(base.join(folder).join("NativeMessagingHosts").join(file))
    }

    fn write(&self, browser: &Browser) -> Result<(), String> {
        let place = self.place(browser)?;
        let content = manifest(browser.family, &self.program);
        let failed = |error: io::Error| crate::explain(place.display(), error);
        if fs::read(&place).ok().as_ref() != Some(&content) {
            if let Some(folder) = place.parent() {
                fs::create_dir_all(folder).map_err(failed)?;
            }
            fs::write(&place, content).map_err(failed)?;
        }
        if self.is_trial {
            return Ok(());
        }
        registry::point_to(browser.family, &place)
    }

    /// Whether the extension in this browser can reach a program of Viareto,
    /// or why it never can. The page Diagnostics looks closer.
    pub fn is_there(&self, browser: &Browser) -> Result<bool, String> {
        self.place(browser).map(|place| place.is_file())
    }

    /// Every file that Viareto can have written, also for a browser that is
    /// gone.
    fn all(&self) -> Vec<PathBuf> {
        let file = format!("{NAME}.json");
        if cfg!(windows) {
            let folder = self.config.join("Viareto").join("hosts");
            return vec![folder.join("chromium.json"), folder.join("firefox.json")];
        }
        let (base, firefox) = if cfg!(target_os = "macos") {
            let support = self.home.join("Library/Application Support");
            let firefox = support.join("Mozilla/NativeMessagingHosts");
            (support, firefox)
        } else {
            let firefox = self.home.join(".mozilla/native-messaging-hosts");
            (self.config.clone(), firefox)
        };
        let platform = crate::host();
        let known = platform.into_iter().flat_map(browsers::verified);
        let folders = known
            .filter(|known| known.family == Family::Chromium)
            .flat_map(|known| known.data(platform.unwrap_or(Platform::Linux)))
            .map(|folder| base.join(folder).join("NativeMessagingHosts"));
        folders
            .chain([firefox])
            .map(|folder| folder.join(&file))
            .collect()
    }
}

/// Whether the browser can have the extension at all.
fn has_extension(browser: &Browser) -> bool {
    matches!(browser.family, Family::Chromium | Family::Firefox)
}

impl PageHosts for Hosts {
    fn set(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)> {
        let browsers = browsers.iter().filter(|browser| has_extension(browser));
        browsers
            .map(|browser| (browser.name.clone(), self.write(browser)))
            .collect()
    }

    fn look(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)> {
        let is_there = |browser: &Browser| {
            let place = self.place(browser)?;
            let content = fs::read(&place).ok();
            if content != Some(manifest(browser.family, &self.program)) {
                return Err(viareto_core::say!(
                    "host-missing",
                    path = place.display().to_string()
                ));
            }
            if self.is_trial {
                return Ok(());
            }
            registry::points_to(browser.family, &place)
        };
        let browsers = browsers.iter().filter(|browser| has_extension(browser));
        browsers
            .map(|browser| (browser.name.clone(), is_there(browser)))
            .collect()
    }

    fn remove(&self) -> Result<Vec<String>, PortError> {
        let mut removed = if self.is_trial {
            Vec::new()
        } else {
            registry::remove()
        };
        for path in self.all() {
            match fs::remove_file(&path) {
                Ok(()) => removed.push(path.display().to_string()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(PortError::new(crate::explain(path.display(), error)));
                }
            }
            // Only an empty folder goes, and the browser makes its own again.
            if let Some(folder) = path.parent() {
                let _ = fs::remove_dir(folder);
            }
        }
        Ok(removed)
    }
}

/// What the file says, for the program that answers.
fn manifest(family: Family, program: &Path) -> Vec<u8> {
    let mut content = json!({
        "name": NAME,
        "description": "Viareto decides where a link opens",
        "path": program,
        "type": "stdio",
    });
    match family {
        Family::Firefox => content["allowed_extensions"] = json!([FIREFOX]),
        _ => {
            let origins = CHROMIUM.map(|id| format!("chrome-extension://{id}/"));
            content["allowed_origins"] = json!(origins);
        }
    }
    serde_json::to_vec_pretty(&content).expect("texts and lists serialize")
}

/// Windows has the place of the file in the registry.
#[cfg(windows)]
mod registry {
    use std::path::Path;

    use viareto_core::target::Family;
    use windows_registry::CURRENT_USER;

    use super::NAME;

    /// Brave, Vivaldi and most others read the key of Chrome.
    const CHROMIUM: [&str; 3] = [
        r"Software\Google\Chrome",
        r"Software\Chromium",
        r"Software\Microsoft\Edge",
    ];
    const FIREFOX: [&str; 1] = [r"Software\Mozilla"];

    fn keys(family: Family) -> impl Iterator<Item = String> {
        let vendors: &[&str] = match family {
            Family::Firefox => &FIREFOX,
            _ => &CHROMIUM,
        };
        vendors
            .iter()
            .map(|vendor| format!(r"{vendor}\NativeMessagingHosts\{NAME}"))
    }

    pub fn point_to(family: Family, file: &Path) -> Result<(), String> {
        for key in keys(family) {
            CURRENT_USER
                .create(&key)
                .and_then(|key| key.set_string("", file.display().to_string()))
                .map_err(|error| crate::explain(key, error.message()))?;
        }
        Ok(())
    }

    pub fn points_to(family: Family, file: &Path) -> Result<(), String> {
        for key in keys(family) {
            let value = CURRENT_USER.open(&key).and_then(|key| key.get_string(""));
            if value.ok().as_deref() != Some(file.display().to_string().as_str()) {
                return Err(viareto_core::say!("host-registry", key = key));
            }
        }
        Ok(())
    }

    pub fn remove() -> Vec<String> {
        let all = keys(Family::Chromium).chain(keys(Family::Firefox));
        all.filter(|key| CURRENT_USER.remove_tree(key).is_ok())
            .collect()
    }
}

#[cfg(not(windows))]
mod registry {
    use std::path::Path;

    use viareto_core::target::Family;

    pub fn point_to(_: Family, _: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn points_to(_: Family, _: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn remove() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::browser;

    #[test]
    fn the_files_come_and_go_with_the_option() {
        let folder = tempfile::tempdir().unwrap();
        let hosts = Hosts {
            program: folder.path().join("viareto-cli"),
            home: folder.path().to_owned(),
            config: folder.path().join(".config"),
            is_trial: true,
        };
        let id = if cfg!(target_os = "macos") {
            "com.google.Chrome"
        } else {
            "google-chrome"
        };
        let chrome = browser(id, "Chrome", Family::Chromium);
        let firefox = browser("firefox", "Firefox", Family::Firefox);
        let safari = browser("safari", "Safari", Family::Safari);
        let unknown = browser("unknown", "Unknown", Family::Chromium);
        let all = [chrome, firefox, safari, unknown];
        assert!(hosts.look(&all).iter().all(|(_, result)| result.is_err()));
        let written = hosts.set(&all);
        let names: Vec<_> = written
            .iter()
            .map(|(name, result)| (name.as_str(), result.is_ok()))
            .collect();
        // Windows has one file for all browsers of a family, so there it does
        // not matter whether Viareto knows this one.
        let expected = [
            ("Chrome", true),
            ("Firefox", true),
            ("Unknown", cfg!(windows)),
        ];
        assert_eq!(names, expected);
        assert_eq!(
            hosts.look(&all),
            hosts
                .set(&all)
                .into_iter()
                .map(|(name, result)| {
                    let why = "Viareto does not know where it keeps its data";
                    (name, result.map_err(|_| why.to_owned()))
                })
                .collect::<Vec<_>>()
        );
        for browser in &all[..2] {
            let content = fs::read(hosts.place(browser).unwrap()).unwrap();
            let content: serde_json::Value = serde_json::from_slice(&content).unwrap();
            assert_eq!(content["name"], NAME);
            assert_eq!(content["path"], hosts.program.to_str().unwrap());
            let names = match browser.family {
                Family::Firefox => &content["allowed_extensions"][0],
                _ => &content["allowed_origins"][0],
            };
            assert!(names.is_string(), "{content}");
        }
        assert_eq!(hosts.remove().unwrap().len(), 2);
        assert_eq!(hosts.remove().unwrap(), Vec::<String>::new());
        assert!(!hosts.place(&all[0]).unwrap().parent().unwrap().exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_browser_in_a_sandbox_cannot_start_the_program() {
        let hosts = Hosts::new(Path::new("/usr/bin/viareto"));
        assert_eq!(hosts.program, Path::new("/usr/bin/viareto-cli"));
        for (path, name) in [
            (
                "/var/lib/flatpak/exports/share/applications/a.desktop",
                "Flatpak",
            ),
            ("/var/lib/snapd/desktop/applications/a.desktop", "Snap"),
        ] {
            let mut browser = browser("firefox", "Firefox", Family::Firefox);
            browser.path = path.into();
            assert!(hosts.place(&browser).unwrap_err().contains(name));
        }
    }
}
