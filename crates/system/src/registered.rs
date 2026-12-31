//! Browsers in the Windows registry: where they are, what they are called and
//! how they start.
//!
//! The keys are described at
//! <https://learn.microsoft.com/en-us/windows/win32/shell/default-programs>
//! and <https://learn.microsoft.com/en-us/windows/win32/shell/start-menu-reg>.
//! The keys of an app from a package are not documented. Windows writes them
//! itself, and they were read on an installation.
//! This module reads through [`Tree`], so its tests run on every system.

use std::path::PathBuf;

use viareto_core::link::OWN_SCHEME;
use viareto_core::target::AppId;

use crate::found::Found;

const BROWSERS: &str = r"Software\Clients\StartMenuInternet";
const APPS: &str = r"Software\RegisteredApplications";
const CLASSES: &str = r"Software\Classes";

/// Internet Explorer stays registered on systems where it no longer starts.
/// <https://learn.microsoft.com/en-us/lifecycle/announcements/internet-explorer-11-end-of-support-windows-10>
const RETIRED: &str = "IEXPLORE.EXE";

/// One of the two parts of the registry apps register in: the user's and the
/// machine's.
pub trait Tree {
    fn keys(&self, path: &str) -> Vec<String>;
    /// The names of the values of a key.
    fn names(&self, path: &str) -> Vec<String>;
    /// A text. The empty name is the default value of the key.
    fn text(&self, path: &str, name: &str) -> Option<String>;
}

/// An app that opens web links.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registered {
    pub found: Found,
    /// The command for a link, with a code such as `%1` in its place.
    pub command: String,
    /// The class the app names for https links. The user's choice of a
    /// default browser is stored as one.
    pub class: Option<String>,
}

/// Every app registered for web links. The user's registration comes before
/// the machine's, as in the system's own lookup.
pub fn apps(trees: &[&dyn Tree]) -> Vec<Registered> {
    let mut apps: Vec<Registered> = Vec::new();
    let browsers = trees.iter().flat_map(|tree| {
        tree.keys(BROWSERS)
            .into_iter()
            .filter(|key| !key.eq_ignore_ascii_case(RETIRED))
            .filter_map(|key| browser(trees, *tree, &key))
    });
    let others = trees.iter().flat_map(|tree| {
        tree.names(APPS)
            .into_iter()
            .filter_map(|name| other(trees, *tree, &name))
    });
    for app in browsers.chain(others) {
        let is_listed = apps.iter().any(|listed| {
            listed.found.id == app.found.id
                || listed
                    .found
                    .path
                    .as_os_str()
                    .eq_ignore_ascii_case(app.found.path.as_os_str())
        });
        if !is_listed {
            apps.push(app);
        }
    }
    apps
}

fn text(tree: &dyn Tree, path: &str, name: &str) -> Option<String> {
    tree.text(path, name)
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn link_class(tree: &dyn Tree, capabilities: &str) -> Option<String> {
    text(tree, &format!(r"{capabilities}\URLAssociations"), "https")
}

/// The command of the class an app names for https links.
fn link_command(trees: &[&dyn Tree], tree: &dyn Tree, capabilities: &str) -> Option<String> {
    let class = link_class(tree, capabilities)?;
    let key = format!(r"{CLASSES}\{class}\shell\open\command");
    trees.iter().find_map(|tree| text(*tree, &key, ""))
}

fn browser(trees: &[&dyn Tree], tree: &dyn Tree, key: &str) -> Option<Registered> {
    let path = format!(r"{BROWSERS}\{key}");
    let capabilities = format!(r"{path}\Capabilities");
    let start = text(tree, &format!(r"{path}\shell\open\command"), "")?;
    let name = text(tree, &path, "")
        .or_else(|| text(tree, &capabilities, "ApplicationName"))
        .unwrap_or_else(|| key.to_owned());
    Some(Registered {
        found: Found {
            id: AppId::new(key),
            name,
            program: program(&start)?.parent().map(PathBuf::from),
            path: program(&start)?,
            is_browser: true,
            declares_shortcuts: false,
        },
        command: link_command(trees, tree, &capabilities).unwrap_or(start),
        class: link_class(tree, &capabilities),
    })
}

/// An app that takes web links and is not registered as a browser.
fn other(trees: &[&dyn Tree], tree: &dyn Tree, id: &str) -> Option<Registered> {
    let capabilities = text(tree, APPS, id)?;
    let capabilities = capabilities.trim_matches('\\');
    let is_browser_key = capabilities
        .get(..BROWSERS.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(BROWSERS));
    if is_browser_key {
        return None;
    }
    // A packaged app without a program of its own names a class without a
    // command. It needs an activation that this module does not know.
    let command = link_command(trees, tree, capabilities)?;
    let packaged = packaged(trees, tree, capabilities);
    let is_browser = packaged.is_some() && opens_pages(tree, capabilities);
    // The name of the registration of a package changes with its version.
    let id = packaged.unwrap_or_else(|| id.to_owned());
    Some(Registered {
        found: Found {
            name: text(tree, capabilities, "ApplicationName").unwrap_or_else(|| id.clone()),
            id: AppId::new(id),
            program: program(&command)?.parent().map(PathBuf::from),
            path: program(&command)?,
            is_browser,
            declares_shortcuts: false,
        },
        command,
        class: link_class(tree, capabilities),
    })
}

/// The identity of an app from a package, such as `Mozilla.Firefox_0123456789abc!App`.
fn packaged(trees: &[&dyn Tree], tree: &dyn Tree, capabilities: &str) -> Option<String> {
    let class = link_class(tree, capabilities)?;
    let key = format!(r"{CLASSES}\{class}\Application");
    trees
        .iter()
        .find_map(|tree| text(*tree, &key, "AppUserModelID"))
        .filter(|id| package(&AppId::new(id.as_str())).is_some())
}

/// The family name of the package an app is from. It stays the same in every
/// version. `None` for an app without a package.
pub fn package(id: &AppId) -> Option<&str> {
    let (family, app) = id.as_str().split_once('!')?;
    let (name, publisher) = family.rsplit_once('_')?;
    (!name.is_empty() && !publisher.is_empty() && !app.is_empty()).then_some(family)
}

/// What Windows asks of a browser: http besides https, and web pages.
fn opens_pages(tree: &dyn Tree, capabilities: &str) -> bool {
    let files = format!(r"{capabilities}\FileAssociations");
    text(tree, &format!(r"{capabilities}\URLAssociations"), "http").is_some()
        && [".htm", ".html"]
            .iter()
            .any(|ending| text(tree, &files, ending).is_some())
}

/// The program that Windows starts for the links of Viareto's own scheme. The
/// class with the name of the scheme says it, and nobody else has one.
pub fn own_program(trees: &[&dyn Tree]) -> Option<PathBuf> {
    let key = format!(r"{CLASSES}\{OWN_SCHEME}\shell\open\command");
    let command = trees.iter().find_map(|tree| text(*tree, &key, ""))?;
    program(&command)
}

/// The program a command starts. Old installers write a path with spaces
/// without quotes.
pub fn program(command: &str) -> Option<PathBuf> {
    split(command).into_iter().next().map(PathBuf::from)
}

/// The arguments that open one link. The link replaces its code, whatever it
/// contains, and is added at the end of a command without one.
pub fn arguments(command: &str, link: &str) -> Vec<String> {
    let mut placed = false;
    let mut arguments: Vec<String> = split(command)
        .into_iter()
        .skip(1)
        .map(|word| {
            let code = ["%1", "%l", "%L", "%u", "%U"]
                .into_iter()
                .find_map(|code| word.split_once(code));
            match code {
                Some((before, after)) => {
                    placed = true;
                    format!("{before}{link}{after}")
                }
                None => word,
            }
        })
        .collect();
    if !placed {
        arguments.push(link.to_owned());
    }
    arguments
}

/// The words of a text with arguments only, as a shortcut has it.
pub fn arguments_of(text: &str) -> Vec<String> {
    split(&format!("\"\" {text}")).into_iter().skip(1).collect()
}

/// Splits a command the way a Windows program splits its own command line:
/// backslashes count only before a quote.
/// <https://learn.microsoft.com/en-us/cpp/c-language/parsing-c-command-line-arguments>
fn split(command: &str) -> Vec<String> {
    let command = command.trim();
    let mut words = Vec::new();
    let mut rest = command;
    // The program has rules of its own: no escapes, and quotes are optional.
    if let Some(quoted) = command.strip_prefix('"') {
        let end = quoted.find('"').unwrap_or(quoted.len());
        words.push(quoted[..end].to_owned());
        rest = quoted.get(end + 1..).unwrap_or_default();
    } else if !command.is_empty() {
        let lower = command.to_ascii_lowercase();
        let end = lower
            .match_indices(".exe")
            .map(|(at, found)| at + found.len())
            .find(|&end| {
                command[end..].is_empty() || command[end..].starts_with(char::is_whitespace)
            })
            .or_else(|| command.find(char::is_whitespace))
            .unwrap_or(command.len());
        words.push(command[..end].to_owned());
        rest = &command[end..];
    }

    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut backslashes = 0;
    for character in rest.chars() {
        if character == '\\' {
            backslashes += 1;
            continue;
        }
        if character == '"' {
            let word = word.get_or_insert_default();
            word.extend(std::iter::repeat_n('\\', backslashes / 2));
            if backslashes % 2 == 1 {
                word.push('"');
            } else {
                quoted = !quoted;
            }
            backslashes = 0;
            continue;
        }
        if backslashes > 0 {
            word.get_or_insert_default()
                .extend(std::iter::repeat_n('\\', backslashes));
            backslashes = 0;
        }
        if character.is_whitespace() && !quoted {
            words.extend(word.take());
        } else {
            word.get_or_insert_default().push(character);
        }
    }
    if backslashes > 0 {
        word.get_or_insert_default()
            .extend(std::iter::repeat_n('\\', backslashes));
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A registry export: `[key]`, then `name=text` or `@=text`.
    #[derive(Default)]
    struct Export(BTreeMap<String, BTreeMap<String, String>>);

    impl Export {
        fn new(text: &str) -> Export {
            let mut keys: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
            let mut current = String::new();
            for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
                if let Some(key) = line.strip_prefix('[').and_then(|key| key.strip_suffix(']')) {
                    current = key.to_owned();
                    keys.entry(current.clone()).or_default();
                } else {
                    let (name, text) = line.split_once('=').expect("a value");
                    let name = if name == "@" { "" } else { name };
                    keys.get_mut(&current)
                        .expect("a key first")
                        .insert(name.to_owned(), text.to_owned());
                }
            }
            Export(keys)
        }
    }

    impl Tree for Export {
        fn keys(&self, path: &str) -> Vec<String> {
            let mut keys: Vec<String> = self
                .0
                .keys()
                .filter_map(|key| key.strip_prefix(path)?.strip_prefix('\\'))
                .filter_map(|rest| rest.split('\\').next())
                .map(str::to_owned)
                .collect();
            keys.dedup();
            keys
        }

        fn names(&self, path: &str) -> Vec<String> {
            self.0
                .get(path)
                .into_iter()
                .flat_map(|values| values.keys().cloned())
                .collect()
        }

        fn text(&self, path: &str, name: &str) -> Option<String> {
            self.0.get(path)?.get(name).cloned()
        }
    }

    #[test]
    fn the_program_for_the_own_scheme_is_found() {
        let mine = Export::new(
            r#"
            [Software\Classes\viareto\shell\open\command]
            @="C:\Apps\Viareto\viareto.exe" --open-link "%1"
            "#,
        );
        let nobody = Export::default();
        let program = own_program(&[&nobody, &mine]);
        assert_eq!(program, Some(r"C:\Apps\Viareto\viareto.exe".into()));
        assert_eq!(own_program(&[&nobody]), None);
    }

    const MACHINE: &str = r#"
        [Software\Clients\StartMenuInternet\Google Chrome]
        @=Google Chrome
        [Software\Clients\StartMenuInternet\Google Chrome\shell\open\command]
        @="C:\Program Files\Google\Chrome\Application\chrome.exe"
        [Software\Clients\StartMenuInternet\Google Chrome\Capabilities]
        ApplicationName=Google Chrome
        [Software\Clients\StartMenuInternet\Google Chrome\Capabilities\URLAssociations]
        https=ChromeHTML
        [Software\Classes\ChromeHTML\shell\open\command]
        @="C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument %1
        [Software\Clients\StartMenuInternet\IEXPLORE.EXE]
        @=Internet Explorer
        [Software\Clients\StartMenuInternet\IEXPLORE.EXE\shell\open\command]
        @=C:\Program Files\Internet Explorer\iexplore.exe
        [Software\Clients\StartMenuInternet\Broken]
        @=No command
        [Software\Clients\StartMenuInternet\Firefox-308046B0AF4A39CB]
        @=Mozilla Firefox
        [Software\Clients\StartMenuInternet\Firefox-308046B0AF4A39CB\shell\open\command]
        @="C:\Program Files\Mozilla Firefox\firefox.exe"
        [Software\RegisteredApplications]
        Google Chrome=Software\Clients\StartMenuInternet\Google Chrome\Capabilities
        Terminal=Software\Terminal\Capabilities
        Paint=Software\Paint\Capabilities
        Packaged=Software\Packaged\Capabilities
        AppX5ese967=Software\Fox\Capabilities
        AppX0pb0k8k=Software\Chat\Capabilities
        [Software\Terminal\Capabilities]
        ApplicationName=A Terminal
        [Software\Terminal\Capabilities\URLAssociations]
        https=Terminal.Url
        [Software\Classes\Terminal.Url\shell\open\command]
        @=C:\Tools\My Terminal\term.exe --open "%1" --wait
        [Software\Paint\Capabilities]
        ApplicationName=Paint
        [Software\Packaged\Capabilities\URLAssociations]
        https=AppX123
        [Software\Classes\AppX123\Application]
        AppUserModelID=Packaged_1!App
        [Software\Fox\Capabilities]
        ApplicationName=Fox
        [Software\Fox\Capabilities\FileAssociations]
        .html=AppX4
        [Software\Fox\Capabilities\URLAssociations]
        http=AppX5
        https=AppX6
        [Software\Classes\AppX6\Application]
        AppUserModelID=Example.Fox_jag0gd4e3s9p2!App
        [Software\Classes\AppX6\shell\open\command]
        @="C:\Program Files\WindowsApps\Example.Fox_1.0_x64__jag0gd4e3s9p2\fox.exe" -url "%1"
        [Software\Chat\Capabilities\URLAssociations]
        https=AppX7
        [Software\Classes\AppX7\Application]
        AppUserModelID=Example.Chat_jag0gd4e3s9p2!App
        [Software\Classes\AppX7\shell\open\command]
        @="C:\Program Files\WindowsApps\Example.Chat_1.0_x64__jag0gd4e3s9p2\chat.exe" "%1"
    "#;

    const USER: &str = r#"
        [Software\Clients\StartMenuInternet\Google Chrome.4NHGWABC]
        @=Google Chrome
        [Software\Clients\StartMenuInternet\Google Chrome.4NHGWABC\shell\open\command]
        @="C:\Users\me\AppData\Local\Google\Chrome\Application\chrome.exe"
        [Software\Clients\StartMenuInternet\Google Chrome]
        @=My Chrome
        [Software\Clients\StartMenuInternet\Google Chrome\shell\open\command]
        @="C:\PROGRAM FILES\Google\Chrome\Application\chrome.exe"
    "#;

    #[test]
    fn browsers_of_the_user_and_the_machine_are_listed_once() {
        let (user, machine) = (Export::new(USER), Export::new(MACHINE));
        let apps = apps(&[&user, &machine]);
        let seen: Vec<_> = apps
            .iter()
            .map(|app| {
                (
                    app.found.id.as_str(),
                    app.found.name.as_str(),
                    app.found.is_browser,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("Google Chrome", "My Chrome", true),
                ("Google Chrome.4NHGWABC", "Google Chrome", true),
                ("Firefox-308046B0AF4A39CB", "Mozilla Firefox", true),
                (
                    "Example.Chat_jag0gd4e3s9p2!App",
                    "Example.Chat_jag0gd4e3s9p2!App",
                    false
                ),
                ("Example.Fox_jag0gd4e3s9p2!App", "Fox", true),
                ("Terminal", "A Terminal", false),
            ]
        );
        let package = |at: usize| package(&apps[at].found.id);
        assert_eq!(package(4), Some("Example.Fox_jag0gd4e3s9p2"));
        assert_eq!(package(0), None);
        assert_eq!(
            apps[5].found.path,
            PathBuf::from(r"C:\Tools\My Terminal\term.exe")
        );
    }

    #[test]
    fn a_link_takes_the_place_of_its_code() {
        let link = r#"https://a.example/?q="a b"&x=%1\"#;
        let machine = Export::new(MACHINE);
        let apps = apps(&[&machine]);
        let command = |id: &str| {
            let id = AppId::new(id);
            apps.iter()
                .find(|app| app.found.id == id)
                .map(|app| app.command.clone())
                .unwrap()
        };
        assert_eq!(
            arguments(&command("Google Chrome"), link),
            ["--single-argument", link]
        );
        assert_eq!(
            arguments(&command("Terminal"), link),
            ["--open", link, "--wait"]
        );
        assert_eq!(arguments(r#""C:\b.exe""#, link), [link]);
        assert_eq!(
            arguments(r"C:\b.exe --url=%1", link),
            [format!("--url={link}")]
        );
    }

    #[test]
    fn a_command_is_split_like_windows_does() {
        let words = |command: &str| split(command);
        assert_eq!(
            words(r#""C:\A B\b.exe" -x "c d" e\\f "g\"h" "i\\" j"#),
            [r"C:\A B\b.exe", "-x", "c d", r"e\\f", "g\"h", r"i\", "j"]
        );
        assert_eq!(
            words(r"C:\Program Files\B.EXE -url %1"),
            [r"C:\Program Files\B.EXE", "-url", "%1"]
        );
        assert_eq!(words(r"C:\x.exe.d\run arg"), [r"C:\x.exe.d\run", "arg"]);
        assert_eq!(words(r#"run "" \"#), ["run", "", r"\"]);
        assert!(words("  ").is_empty());
        assert_eq!(program(""), None);
    }
}
