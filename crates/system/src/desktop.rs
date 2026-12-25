//! Desktop entries: what an app is called, what it opens and how it starts.
//!
//! The format is the freedesktop.org Desktop Entry Specification,
//! <https://specifications.freedesktop.org/desktop-entry/latest/>. This
//! module only reads text, so its tests run on every system.

use std::collections::HashMap;

use viareto_core::browsers::{WEB_APP, WEB_APP_PAGE};

/// What Viareto needs from one entry.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Entry {
    pub name: String,
    /// The command, split into arguments, with its field codes.
    pub exec: Vec<String>,
    /// A program that has to exist for the entry to count.
    pub try_exec: Option<String>,
    /// The user deleted the entry.
    pub hidden: bool,
    /// The entry is not for menus.
    pub no_display: bool,
    /// The only desktops that show the entry, if it names any.
    pub only_shown_in: Vec<String>,
    pub not_shown_in: Vec<String>,
    pub mime_types: Vec<String>,
    pub categories: Vec<String>,
    /// The class of the app's windows under X11.
    pub window_class: Option<String>,
    /// The desktop starts the app over the session bus, not with its command.
    pub is_on_the_bus: bool,
}

impl Entry {
    /// Reads the entry of an application. `None` for another kind of entry
    /// and for one without a command. `locales` are the spellings to look
    /// for, the best one first.
    pub fn parse(text: &str, locales: &[String]) -> Option<Entry> {
        let mut values: HashMap<&str, &str> = HashMap::new();
        let mut in_entry = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
            } else if in_entry
                && !line.starts_with('#')
                && let Some((key, value)) = line.split_once('=')
            {
                values.entry(key.trim()).or_insert(value.trim());
            }
        }
        let text = |key: &str| {
            values
                .get(key)
                .map(|value| unescape(value))
                .filter(|value| !value.is_empty())
        };
        let is_set = |key: &str| values.get(key) == Some(&"true");
        let list = |key: &str| -> Vec<String> {
            values
                .get(key)
                .into_iter()
                .flat_map(|value| value.split(';'))
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        };
        // An entry that only hides another one needs no more than the key.
        let hidden = is_set("Hidden");
        if !hidden && values.get("Type") != Some(&"Application") {
            return None;
        }
        let exec = text("Exec").and_then(|exec| split(&exec));
        if !hidden && exec.is_none() {
            return None;
        }
        let name = locales
            .iter()
            .find_map(|locale| text(&format!("Name[{locale}]")))
            .or_else(|| text("Name"))
            .unwrap_or_default();
        Some(Entry {
            name,
            exec: exec.unwrap_or_default(),
            try_exec: text("TryExec"),
            hidden,
            no_display: is_set("NoDisplay"),
            only_shown_in: list("OnlyShowIn"),
            not_shown_in: list("NotShowIn"),
            mime_types: list("MimeType"),
            categories: list("Categories"),
            window_class: text("StartupWMClass"),
            is_on_the_bus: is_set("DBusActivatable"),
        })
    }

    /// Whether the user sees the app on this desktop. A desktop can have
    /// several names, and the first one that the entry mentions decides.
    pub fn is_shown(&self, desktops: &[String]) -> bool {
        let decided = desktops.iter().find_map(|desktop| {
            if self.only_shown_in.contains(desktop) {
                Some(true)
            } else if self.not_shown_in.contains(desktop) {
                Some(false)
            } else {
                None
            }
        });
        !self.no_display && decided.unwrap_or(self.only_shown_in.is_empty())
    }

    pub fn opens(&self, mime_type: &str) -> bool {
        self.mime_types
            .iter()
            .any(|listed| listed.eq_ignore_ascii_case(mime_type))
    }

    /// A browser made the app from a web page.
    pub fn is_web_app(&self) -> bool {
        self.exec.iter().any(|word| word.starts_with(WEB_APP))
    }

    /// The commands that open these arguments. A known browser takes all of
    /// them at once, with its switches. Another app gets what its field code
    /// says: `%U` is a list, `%u` a single link and so a start for each. A web
    /// app takes one link at a time.
    pub fn commands(&self, arguments: &[String], takes_all: bool) -> Vec<Vec<String>> {
        if self.is_web_app() && !arguments.is_empty() {
            let page = |argument: &String| {
                // A scheme that the app has registered needs no switch.
                let is_page = ["https:", "http:"]
                    .iter()
                    .any(|scheme| argument.starts_with(scheme));
                let switch = if is_page { WEB_APP_PAGE } else { "" };
                self.command(&[format!("{switch}{argument}")])
            };
            return arguments.iter().map(page).collect();
        }
        let list = self
            .exec
            .iter()
            .any(|word| matches!(word.as_str(), "%U" | "%F"));
        if arguments.is_empty() || takes_all || list {
            return vec![self.command(arguments)];
        }
        arguments
            .iter()
            .map(|argument| self.command(std::slice::from_ref(argument)))
            .collect()
    }

    fn command(&self, arguments: &[String]) -> Vec<String> {
        let mut command = Vec::new();
        let mut placed = false;
        for word in &self.exec {
            match word.as_str() {
                "%u" | "%U" | "%f" | "%F" => {
                    // The specification allows one of these codes.
                    if !placed {
                        command.extend_from_slice(arguments);
                        placed = true;
                    }
                }
                // The icon and codes that are no longer used.
                "%i" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" | "%k" => {}
                word => {
                    let (word, used) = self.fill(word, arguments.first());
                    placed |= used;
                    command.push(word);
                }
            }
        }
        if !placed {
            command.extend_from_slice(arguments);
        }
        command
    }

    /// Fills the codes inside a longer word, such as `--url=%u`.
    fn fill(&self, word: &str, argument: Option<&String>) -> (String, bool) {
        let mut filled = String::with_capacity(word.len());
        let mut used = false;
        let mut characters = word.chars();
        while let Some(character) = characters.next() {
            if character != '%' {
                filled.push(character);
                continue;
            }
            match characters.next() {
                Some('%') => filled.push('%'),
                Some('u' | 'U' | 'f' | 'F') => {
                    filled.push_str(argument.map_or("", String::as_str));
                    used |= argument.is_some();
                }
                Some('c') => filled.push_str(&self.name),
                _ => {}
            }
        }
        (filled, used)
    }
}

/// The escapes of a string value.
fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            // Left for the quoting rules of `Exec`.
            Some(other) => text.extend(['\\', other]),
            None => text.push('\\'),
        }
    }
    text
}

/// Splits a command at its spaces, by the quoting rules of `Exec`. `None`
/// when a quote is not closed or nothing is left.
fn split(exec: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut characters = exec.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' => word.get_or_insert_default().push(characters.next()?),
            ' ' | '\t' | '\n' if !quoted => words.extend(word.take()),
            other => word.get_or_insert_default().push(other),
        }
    }
    if quoted {
        return None;
    }
    words.extend(word);
    (!words.is_empty()).then_some(words)
}

/// The spellings of a locale such as `de_AT.UTF-8@euro` in the order the
/// specification looks for them.
pub fn locales(value: &str) -> Vec<String> {
    let (rest, modifier) = match value.split_once('@') {
        Some((rest, modifier)) => (rest, Some(modifier)),
        None => (value, None),
    };
    let rest = rest.split('.').next().unwrap_or_default();
    if matches!(rest, "" | "C" | "POSIX") {
        return Vec::new();
    }
    let language = rest.split('_').next().unwrap_or(rest);
    let mut names = Vec::new();
    for base in [rest, language] {
        for name in [
            modifier.map(|modifier| format!("{base}@{modifier}")),
            Some(base.to_owned()),
        ]
        .into_iter()
        .flatten()
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// Writes a word of a command so that [`Entry::parse`] and every desktop
/// read it back as it is. A plain path stays without quotes, because
/// `xdg-settings` does not find a program in quotes.
pub fn quote(word: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._-+".contains(c);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word.to_owned();
    }
    let mut quoted = String::from("\"");
    for character in word.chars() {
        match character {
            // The quoted word is read as a string value first, which takes
            // one level of backslashes away.
            '"' | '`' | '$' => quoted.extend(["\\\\", &character.to_string()]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(body: &str) -> Entry {
        Entry::parse(
            &format!("[Desktop Entry]\nType=Application\n{body}"),
            &locales("de_AT.UTF-8"),
        )
        .expect("an application")
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn an_entry_is_read_with_its_localized_name() {
        let found = entry(
            "Version=1.0\nName=Web\nName[de]=Netz\n# Name=No\nExec=browser %u\n\
             MimeType=text/html;x-scheme-handler/https;\nCategories=Network;WebBrowser;\n\
             NoDisplay=false\n[Desktop Action new]\nName=New window\nExec=browser --new\n",
        );
        assert_eq!(found.name, "Netz");
        assert_eq!(found.exec, ["browser", "%u"]);
        assert!(found.opens("x-scheme-handler/https") && !found.opens("x-scheme-handler/http"));
        assert_eq!(found.categories, ["Network", "WebBrowser"]);
        assert!(!found.hidden && !found.no_display);
    }

    #[test]
    fn an_entry_that_starts_nothing_is_none() {
        let parse = |text: &str| Entry::parse(text, &[]);
        assert_eq!(
            parse("[Desktop Entry]\nType=Link\nURL=https://a.example\n"),
            None
        );
        assert_eq!(
            parse("[Desktop Entry]\nType=Application\nName=No command\n"),
            None
        );
        assert_eq!(
            parse("[Desktop Entry]\nType=Application\nExec=\"open\n"),
            None
        );
        assert_eq!(parse("not an entry"), None);
        // The way a user hides an entry of the system.
        assert!(parse("[Desktop Entry]\nHidden=true\n").unwrap().hidden);
    }

    #[test]
    fn an_entry_can_be_for_some_desktops_only() {
        let is_shown = |more: &str, desktops: &str| {
            let desktops: Vec<String> = desktops.split_whitespace().map(str::to_owned).collect();
            entry(&format!("Exec=browser %u\n{more}")).is_shown(&desktops)
        };
        assert!(is_shown("", ""));
        assert!(is_shown("", "GNOME"));
        assert!(!is_shown("NoDisplay=true\n", "GNOME"));
        assert!(!is_shown("OnlyShowIn=UbuntuFrame;\n", ""));
        assert!(!is_shown("OnlyShowIn=UbuntuFrame;\n", "ubuntu GNOME"));
        assert!(is_shown("OnlyShowIn=KDE;GNOME;\n", "ubuntu GNOME"));
        assert!(!is_shown("NotShowIn=GNOME;\n", "ubuntu GNOME"));
        assert!(is_shown("NotShowIn=GNOME;\n", "KDE"));
        assert!(is_shown("NotShowIn=GNOME;\n", ""));
        // The name that comes first in the session decides.
        let both = "OnlyShowIn=ubuntu;\nNotShowIn=GNOME;\n";
        assert!(is_shown(both, "ubuntu GNOME"));
        assert!(!is_shown(both, "GNOME ubuntu"));
        assert!(!is_shown("NoDisplay=true\nOnlyShowIn=GNOME;\n", "GNOME"));
    }

    #[test]
    fn quotes_and_escapes_in_a_command_follow_the_specification() {
        let exec = |command: &str| entry(&format!("Exec={command}\n")).exec;
        assert_eq!(
            exec(r#""/opt/My Browser/run"  -x"#),
            ["/opt/My Browser/run", "-x"]
        );
        assert_eq!(
            exec(r#"run "a \\"b\\" \\$HOME""#),
            ["run", r#"a "b" $HOME"#]
        );
        assert_eq!(exec(r#"run "" end"#), ["run", "", "end"]);
        assert_eq!(exec(r"run\\ me"), ["run me"]);
    }

    #[test]
    fn a_link_is_one_argument_whatever_is_in_it() {
        let link = "https://a.example/?q=a b\"c'$(id);%u`x`";
        let arguments = strings(&[link]);
        assert_eq!(
            entry("Exec=browser --flag %u --end").commands(&arguments, false),
            [strings(&["browser", "--flag", link, "--end"])]
        );
        assert_eq!(
            entry("Exec=browser --url=%u").commands(&arguments, false),
            [strings(&["browser", &format!("--url={link}")])]
        );
        assert_eq!(
            entry("Exec=browser").commands(&arguments, false),
            [strings(&["browser", link])]
        );
    }

    #[test]
    fn several_links_go_together_where_the_app_takes_a_list() {
        let links = strings(&["https://a.example/", "https://b.example/"]);
        let (a, b) = (links[0].as_str(), links[1].as_str());
        let list = entry("Exec=browser %U");
        assert_eq!(list.commands(&links, false), [strings(&["browser", a, b])]);
        let single = entry("Exec=browser %u");
        assert_eq!(
            single.commands(&links, false),
            [strings(&["browser", a]), strings(&["browser", b])]
        );
        assert_eq!(single.commands(&links, true), [strings(&["browser", a, b])]);
        assert_eq!(single.commands(&[], false), [strings(&["browser"])]);
    }

    #[test]
    fn a_web_app_gets_each_page_in_a_switch() {
        let links = strings(&["https://a.example/?x=1", "web+chat:room"]);
        let start = ["chromium", "--profile-directory=Default", "--app-id=abc"];
        let page = "--app-launch-url-for-shortcuts-menu-item=https://a.example/?x=1";
        let with = |argument: &str| {
            let mut command = strings(&start);
            command.push(argument.to_owned());
            command
        };
        for code in ["", " %U"] {
            let app = entry(&format!("Exec={}{code}", start.join(" ")));
            assert!(app.is_web_app());
            assert_eq!(
                app.commands(&links, false),
                [with(page), with("web+chat:room")]
            );
            assert_eq!(app.commands(&[], false), [strings(&start)]);
        }
        assert!(!entry("Exec=chromium --app=https://a.example/ %U").is_web_app());
    }

    #[test]
    fn a_flatpak_command_keeps_its_markers() {
        let flatpak = entry(
            "Name=Firefox\nExec=/usr/bin/flatpak run --command=firefox --file-forwarding org.mozilla.firefox @@u %u @@",
        );
        let arguments = strings(&["--private-window", "https://a.example/"]);
        let commands = flatpak.commands(&arguments, true);
        assert_eq!(
            commands[0][4..],
            strings(&[
                "org.mozilla.firefox",
                "@@u",
                "--private-window",
                "https://a.example/",
                "@@"
            ])
        );
    }

    #[test]
    fn other_codes_are_filled_or_dropped() {
        let found = entry("Name=My App\nExec=run --title %c 100%% %i %k %u");
        assert_eq!(
            found.commands(&[], false),
            [strings(&["run", "--title", "My App", "100%"])]
        );
    }

    #[test]
    fn a_locale_is_tried_from_the_most_exact_spelling() {
        assert_eq!(
            locales("de_AT.UTF-8@euro"),
            ["de_AT@euro", "de_AT", "de@euro", "de"]
        );
        assert_eq!(locales("cs"), ["cs"]);
        assert!(locales("C.UTF-8").is_empty() && locales("").is_empty());
    }

    #[test]
    fn a_quoted_program_is_read_back() {
        assert_eq!(quote("/usr/bin/viareto"), "/usr/bin/viareto");
        for program in [
            "/usr/bin/viareto",
            "/opt/My Apps/viareto",
            r#"/x/a"b$c`d\e"#,
            "/x/100%u",
        ] {
            let text = format!(
                "[Desktop Entry]\nType=Application\nExec={} --open-link %u\n",
                quote(program)
            );
            let entry = Entry::parse(&text, &[]).unwrap();
            assert_eq!(
                entry.commands(&["https://a.example/".to_owned()], false),
                [[program, "--open-link", "https://a.example/"]]
            );
        }
    }
}
