//! Apps whose links arrive without a certain sender, for the rule editor.
//!
//! The list has only what was tried or is documented. An app that is not on it
//! may still be unknown at times.

use std::path::Path;

use crate::feature::Platform;
use crate::target::AppId;

/// An app, or a kind of app, that Viareto can only guess.
struct Unsure {
    on: &'static [Platform],
    apps: Apps,
    why: &'static str,
    /// Where the reason is documented, or when it was observed.
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    source: &'static str,
}

enum Apps {
    /// Their identities begin with one of these, in letters of any case.
    Named(&'static [&'static str]),
    /// Their files are in a folder with this in its path.
    In(&'static str),
}

const COMMANDS: &str = "The system names a terminal when you click a link in it. For a link that a \
                        command opens, Viareto can only guess it.";

const ALL: &[Unsure] = &[
    Unsure {
        on: &[Platform::Macos],
        apps: Apps::Named(&["org.libreoffice.script"]),
        why: "It opens links through another program, and macOS names that one.",
        source: "Observed with LibreOffice on macOS 15.8.3 and 26.7.3, 24 December 2026",
    },
    Unsure {
        on: &[Platform::Macos],
        apps: Apps::Named(&[
            "com.apple.terminal",
            "com.googlecode.iterm2",
            "com.mitchellh.ghostty",
            "net.kovidgoyal.kitty",
            "org.alacritty",
            "com.github.wez.wezterm",
        ]),
        why: COMMANDS,
        source: "The command `open` has ended when its link arrives, whatever terminal it runs \
                 in. Observed on macOS 15.8.3 and 26.7.3, 24 December 2026",
    },
    Unsure {
        on: &[Platform::Windows],
        apps: Apps::Named(&["windows.immersivecontrolpanel_"]),
        why: "Windows opens the links of its settings without naming them.",
        source: "The parent is sihost.exe. Observed on Windows 11 24H2 and Windows Server 2025, \
                 24 December 2026",
    },
    Unsure {
        on: &[Platform::Linux],
        apps: Apps::Named(&["org.kde.konsole"]),
        why: COMMANDS,
        source: "xdg-open has ended when Plasma starts the browser. Observed with Plasma 6.3 on \
                 Debian 13, 24 December 2026",
    },
    Unsure {
        on: &[Platform::Linux],
        apps: Apps::Named(&["libreoffice-"]),
        why: "It opens links through another program, which often ends before the link arrives.",
        source: "Observed with LibreOffice and Plasma 6.3 on Debian 13, 24 December 2026",
    },
    Unsure {
        on: &[Platform::Linux],
        apps: Apps::In("/flatpak/"),
        why: "It runs in a sandbox, and the desktop opens its links without naming it.",
        source: "https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.OpenURI.html",
    },
    Unsure {
        on: &[Platform::Linux],
        apps: Apps::In("/snapd/"),
        why: "It runs in a sandbox, and snapd opens its links without naming it.",
        source: "Observed with snapd on Ubuntu 24.04, 24 December 2026: `snap userd` calls \
                 xdg-open",
    },
];

/// Why Viareto can only guess that a link came from this app. `file` is what
/// the system has installed for it.
pub fn why_unsure(app: &AppId, file: Option<&Path>, platform: Platform) -> Option<&'static str> {
    let id = app.as_str().to_ascii_lowercase();
    let file = file.map(Path::to_string_lossy);
    ALL.iter()
        .filter(|entry| entry.on.contains(&platform))
        .find(|entry| match entry.apps {
            Apps::Named(starts) => starts.iter().any(|start| id.starts_with(start)),
            Apps::In(folder) => file.as_ref().is_some_and(|file| file.contains(folder)),
        })
        .map(|entry| entry.why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_says_where_it_is_from() {
        for entry in ALL {
            assert!(
                entry.source.contains("20") || entry.source.starts_with("https://"),
                "{}",
                entry.source
            );
            assert!(entry.why.ends_with('.'));
            if let Apps::Named(starts) = entry.apps {
                assert!(
                    starts
                        .iter()
                        .all(|start| *start == start.to_ascii_lowercase())
                );
            }
        }
    }

    #[test]
    fn an_app_is_found_by_its_identity_or_its_folder() {
        let unsure = |id: &str, file: Option<&str>, platform| {
            why_unsure(&id.into(), file.map(Path::new), platform).is_some()
        };
        assert!(unsure("com.apple.Terminal", None, Platform::Macos));
        assert!(!unsure("com.apple.Terminal", None, Platform::Linux));
        assert!(!unsure("com.tinyspeck.slackmacgap", None, Platform::Macos));
        assert!(unsure(
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            None,
            Platform::Windows
        ));
        let exported = "/var/lib/flatpak/exports/share/applications/org.example.Chat.desktop";
        assert!(unsure("org.example.Chat", Some(exported), Platform::Linux));
        let native = "/usr/share/applications/org.example.Chat.desktop";
        assert!(!unsure("org.example.Chat", Some(native), Platform::Linux));
        assert!(!unsure("org.example.Chat", None, Platform::Linux));
    }
}
