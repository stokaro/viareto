//! The lists that say which app opens which kind of file or link on Linux.
//!
//! The format is the freedesktop.org MIME Applications specification,
//! <https://specifications.freedesktop.org/mime-apps/latest/>. This module
//! only works on text, so its tests run on every system.

const DEFAULTS: &str = "[Default Applications]";

/// The entries listed for a type in one part of a list, the best one first.
fn listed<'a>(text: &'a str, section: &str, kind: &str) -> Vec<&'a str> {
    let mut within = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            within = line == section;
        } else if within
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case(kind)
        {
            return entries(value).collect();
        }
    }
    Vec::new()
}

fn entries(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
}

/// The app that opens a type: the first one of the lists that is installed.
/// `lists` are the contents of the files, the most important one first.
pub fn default_app(
    lists: &[String],
    kind: &str,
    is_installed: &dyn Fn(&str) -> bool,
) -> Option<String> {
    lists
        .iter()
        .flat_map(|text| listed(text, DEFAULTS, kind))
        .find(|entry| is_installed(entry))
        .map(str::to_owned)
}

/// Puts an app first for these types and leaves everything else as it is.
pub fn with_default(text: &str, kinds: &[&str], app: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let start = match lines.iter().position(|line| line.trim() == DEFAULTS) {
        Some(at) => at + 1,
        None => {
            if lines.last().is_some_and(|line| !line.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(DEFAULTS.to_owned());
            lines.len()
        }
    };
    for kind in kinds.iter().rev() {
        let end = lines[start..]
            .iter()
            .position(|line| line.trim_start().starts_with('['))
            .map_or(lines.len(), |length| start + length);
        let line = lines[start..end].iter_mut().find(|line| {
            line.split_once('=')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case(kind))
        });
        match line {
            Some(line) => {
                let others: Vec<String> = line
                    .split_once('=')
                    .into_iter()
                    .flat_map(|(_, value)| entries(value))
                    .filter(|entry| *entry != app)
                    .map(|entry| format!("{entry};"))
                    .collect();
                *line = format!("{kind}={app};{}", others.concat());
            }
            None => lines.insert(start, format!("{kind}={app};")),
        }
    }
    joined(&lines)
}

/// Puts an app right behind the first one that is the default for these kinds.
/// A kind with another default stays as it is.
pub fn with_second(text: &str, kinds: &[&str], first: &str, second: &str) -> String {
    let mut is_default = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with('[') {
                is_default = line.trim() == DEFAULTS;
            }
            let Some((kind, value)) = line.split_once('=').filter(|_| is_default) else {
                return line.to_owned();
            };
            let mut apps = entries(value);
            let is_meant = kinds
                .iter()
                .any(|one| one.eq_ignore_ascii_case(kind.trim()));
            if !is_meant || apps.next() != Some(first) {
                return line.to_owned();
            }
            let others = apps.filter(|app| *app != second);
            let others: String = others.map(|app| format!("{app};")).collect();
            format!("{}={first};{second};{others}", kind.trim())
        })
        .collect();
    joined(&lines)
}

/// Takes an app out of every part of a list.
pub fn without(text: &str, app: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let names_it = line
                .split_once('=')
                .is_some_and(|(_, value)| entries(value).any(|entry| entry == app));
            if !names_it {
                return Some(line.to_owned());
            }
            let (key, value) = line.split_once('=')?;
            let others: Vec<String> = entries(value)
                .filter(|entry| *entry != app)
                .map(|entry| format!("{entry};"))
                .collect();
            (!others.is_empty()).then(|| format!("{}={}", key.trim(), others.concat()))
        })
        .collect();
    joined(&lines)
}

fn joined(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTTPS: &str = "x-scheme-handler/https";
    const LIST: &str = "# mine\n[Added Associations]\nx-scheme-handler/https=viareto.desktop;firefox.desktop;\n\n\
        [Default Applications]\ntext/plain=editor.desktop\nx-scheme-handler/https=firefox.desktop;viareto.desktop\n\n\
        [Removed Associations]\nimage/png=viareto.desktop;\n";

    #[test]
    fn the_first_installed_app_of_the_first_list_opens_links() {
        let lists = [
            "[Default Applications]\nx-scheme-handler/https=gone.desktop;\n".to_owned(),
            LIST.to_owned(),
        ];
        let found = |installed: &'static [&str]| {
            default_app(&lists, HTTPS, &move |app| installed.contains(&app))
        };
        assert_eq!(
            found(&["firefox.desktop", "viareto.desktop"]).as_deref(),
            Some("firefox.desktop")
        );
        assert_eq!(
            found(&["viareto.desktop"]).as_deref(),
            Some("viareto.desktop")
        );
        assert_eq!(found(&[]), None);
        assert_eq!(default_app(&lists, "image/png", &|_| true), None);
    }

    #[test]
    fn a_new_default_leaves_the_rest_of_the_list_alone() {
        let kinds = ["x-scheme-handler/http", HTTPS];
        let changed = with_default(LIST, &kinds, "viareto.desktop");
        assert_eq!(
            changed,
            "# mine\n[Added Associations]\nx-scheme-handler/https=viareto.desktop;firefox.desktop;\n\n\
             [Default Applications]\nx-scheme-handler/http=viareto.desktop;\ntext/plain=editor.desktop\n\
             x-scheme-handler/https=viareto.desktop;firefox.desktop;\n\n\
             [Removed Associations]\nimage/png=viareto.desktop;\n"
        );
        assert_eq!(with_default(&changed, &kinds, "viareto.desktop"), changed);
        assert_eq!(
            with_default("", &kinds, "viareto.desktop"),
            "[Default Applications]\nx-scheme-handler/http=viareto.desktop;\nx-scheme-handler/https=viareto.desktop;\n"
        );
    }

    #[test]
    fn the_app_from_before_comes_second() {
        let kinds = ["x-scheme-handler/http", "x-scheme-handler/https"];
        let list = "[Added Associations]\nx-scheme-handler/http=v.desktop\n\
                    [Default Applications]\nx-scheme-handler/http=v.desktop\n\
                    x-scheme-handler/https=other.desktop\ntext/plain=v.desktop\n";
        let changed = with_second(list, &kinds, "v.desktop", "b.desktop");
        assert_eq!(
            changed,
            list.replace(
                "http=v.desktop\nx-scheme-handler/https",
                "http=v.desktop;b.desktop;\nx-scheme-handler/https"
            )
        );
        assert_eq!(
            with_second(&changed, &kinds, "v.desktop", "b.desktop"),
            changed
        );
        assert!(
            with_second(&changed, &kinds, "v.desktop", "c.desktop")
                .contains("http=v.desktop;c.desktop;b.desktop;\n")
        );
    }

    #[test]
    fn an_app_leaves_no_entry_behind() {
        assert_eq!(
            without(LIST, "viareto.desktop"),
            "# mine\n[Added Associations]\nx-scheme-handler/https=firefox.desktop;\n\n\
             [Default Applications]\ntext/plain=editor.desktop\nx-scheme-handler/https=firefox.desktop;\n\n\
             [Removed Associations]\n"
        );
        assert_eq!(without("", "viareto.desktop"), "");
    }
}
