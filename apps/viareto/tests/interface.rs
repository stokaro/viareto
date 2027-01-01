//! The feature ledger against the interface model: whatever the user sets,
//! chooses or reads for a feature has a control in the description of a
//! surface.

use viareto_core::catalog::FEATURES;
use viareto_ui_model::{Content, Control, Screen, Surface, Tone, samples};

/// Where a feature shows up.
enum Shown {
    /// The controls it needs, by the keys in the samples.
    At(&'static [(Surface, &'static [&'static str])]),
    /// Both paid editions offer a trial and show the free limits.
    FreeMode(&'static [&'static str]),
    /// Why it needs none.
    Nowhere(&'static str),
}

use Shown::{At, Nowhere};
use Surface::{History, Log, Picker, RuleEditor, ScriptEditor, Settings, TrayMenu, Welcome};

const MAP: &[(&str, Shown)] = &[
    (
        "routing.default-browser",
        At(&[
            (Settings, &["not-default", "become-default"]),
            (TrayMenu, &["become-default"]),
            (Welcome, &["become-default", "default-command"]),
        ]),
    ),
    (
        "routing.primary-browser",
        At(&[(Settings, &["primary"]), (TrayMenu, &["primary/firefox"])]),
    ),
    (
        "routing.alternative-browser",
        At(&[(Settings, &["alternative", "alternative-key"])]),
    ),
    ("routing.fallback", At(&[(Log, &["events"])])),
    (
        "routing.several-links",
        Nowhere("the note of the picker says how many links there are"),
    ),
    ("routing.loop-guard", Nowhere("it is always on")),
    ("routing.web-files", Nowhere("files take the way of links")),
    (
        "picker.prompt",
        At(&[(Picker, &["firefox", "chrome:work"])]),
    ),
    (
        "picker.keyboard",
        At(&[(Settings, &["shown/firefox/letter"])]),
    ),
    (
        "picker.link-actions",
        At(&[(
            Picker,
            &["copy", "share", "firefox/new-window", "firefox/private"],
        )]),
    ),
    (
        "picker.background-key",
        Nowhere("the picker's held keys name it"),
    ),
    ("picker.create-rule", At(&[(Picker, &["firefox/rule"])])),
    (
        "picker.appearance",
        At(&[(
            Settings,
            &["icon-size", "names", "link", "badges", "running-only"],
        )]),
    ),
    (
        "picker.skip-when-locked",
        At(&[(Settings, &["skip-when-locked"])]),
    ),
    ("browsers.discover", At(&[(Settings, &["shown"])])),
    (
        "browsers.shown-list",
        At(&[(
            Settings,
            &["shown", "shown/firefox/on", "shown/chrome:work"],
        )]),
    ),
    (
        "browsers.profiles",
        At(&[(
            Settings,
            &["shown/chrome:work", "profiles-refused", "open-permissions"],
        )]),
    ),
    (
        "browsers.private",
        At(&[(Picker, &["firefox/private"]), (RuleEditor, &["target"])]),
    ),
    (
        "browsers.new-window",
        At(&[
            (Picker, &["firefox/new-window"]),
            (RuleEditor, &["new-window"]),
        ]),
    ),
    ("browsers.background", At(&[(RuleEditor, &["background"])])),
    (
        "browsers.launch-only",
        At(&[(TrayMenu, &["primary/firefox"])]),
    ),
    (
        "browsers.web-apps",
        At(&[(RuleEditor, &["target", "web-app"])]),
    ),
    (
        "rules.match-domain",
        At(&[(RuleEditor, &["matcher/0/kind", "matcher/0/value"])]),
    ),
    (
        "rules.match-hostname",
        At(&[(RuleEditor, &["matcher/0/kind"])]),
    ),
    (
        "rules.match-prefix",
        At(&[(RuleEditor, &["matcher/0/kind"])]),
    ),
    (
        "rules.match-contains",
        At(&[(RuleEditor, &["matcher/0/kind"])]),
    ),
    (
        "rules.match-regex",
        At(&[(RuleEditor, &["matcher/1/kind", "matcher/1/value"])]),
    ),
    (
        "rules.source-apps",
        At(&[(
            RuleEditor,
            &["sources", "source-add", "source-identity", "source-unsure"],
        )]),
    ),
    (
        "rules.airdrop",
        At(&[(RuleEditor, &["matcher/4/kind", "matcher/4/value"])]),
    ),
    (
        "rules.order",
        At(&[(Settings, &["rule-list"]), (RuleEditor, &["position"])]),
    ),
    ("rules.targets", At(&[(RuleEditor, &["target"])])),
    (
        "rules.editor",
        At(&[
            (
                Settings,
                &[
                    "rule-add",
                    "rule-edit",
                    "rule-duplicate",
                    "rule-remove-all",
                    "rule/wiki/on",
                ],
            ),
            (
                RuleEditor,
                &[
                    "name",
                    "matchers",
                    "sample",
                    "sample-result",
                    "save",
                    "cancel",
                ],
            ),
        ]),
    ),
    (
        "rules.import-export",
        At(&[(Settings, &["rule-import", "rule-export"])]),
    ),
    (
        "rules.transform-script",
        At(&[(RuleEditor, &["rule-script-on", "rule-script-edit"])]),
    ),
    (
        "rules.shortcut-target",
        At(&[(
            RuleEditor,
            &[
                "target-automation",
                "automation-arguments",
                "allow-automation",
            ],
        )]),
    ),
    ("apps.desktop-apps", At(&[(Settings, &["app/meetings"])])),
    ("apps.alternatives", At(&[(Settings, &["app/videos"])])),
    (
        "links.unwrap",
        At(&[(Settings, &["unwrap", "open-protected"])]),
    ),
    (
        "links.expand",
        At(&[(Settings, &["expand", "expand-hosts", "add-host"])]),
    ),
    ("links.tracking", At(&[(Settings, &["clean"])])),
    ("links.https", At(&[(Settings, &["https"])])),
    (
        "links.global-script",
        At(&[(Settings, &["run-script", "edit-script"])]),
    ),
    (
        "links.script-editor",
        At(&[(
            ScriptEditor,
            &[
                "code",
                "test-link",
                "run",
                "result",
                "console",
                "copy-result",
                "open-result",
            ],
        )]),
    ),
    (
        "clipboard.open",
        At(&[
            (TrayMenu, &["open-copied"]),
            (
                Settings,
                &["key-open-copied", "key-open-copied-alternative"],
            ),
        ]),
    ),
    (
        "clipboard.clean-links",
        At(&[(Settings, &["clean-copied"])]),
    ),
    ("clipboard.mailto", At(&[(Settings, &["strip-mailto"])])),
    (
        "clipboard.music-links",
        At(&[(Settings, &["convert-music"])]),
    ),
    (
        "tray.item",
        At(&[(
            TrayMenu,
            &[
                "open-copied",
                "history",
                "log",
                "settings",
                "feedback",
                "quit",
            ],
        )]),
    ),
    (
        "tray.launch-browsers",
        At(&[(TrayMenu, &["primary/chrome:work"])]),
    ),
    ("tray.icon-style", At(&[(Settings, &["tray-style"])])),
    ("tray.hide-icon", At(&[(Settings, &["tray-visible"])])),
    ("tray.menu-shortcut", At(&[(Settings, &["key-menu"])])),
    (
        "history.recent",
        At(&[
            (Settings, &["keep-history"]),
            (
                History,
                &[
                    "opened",
                    "opened/0/open/firefox",
                    "opened/0/copy",
                    "opened/0/remove",
                    "clear",
                ],
            ),
        ]),
    ),
    (
        "history.log",
        At(&[(Log, &["events", "filter", "copy-log", "log-note"])]),
    ),
    (
        "integration.launch-at-login",
        At(&[
            (Settings, &["start-at-login"]),
            (Welcome, &["start-at-login"]),
        ]),
    ),
    ("integration.handoff", Nowhere("the system shows it")),
    (
        "integration.share",
        Nowhere("the system's share menu shows it"),
    ),
    (
        "integration.services",
        Nowhere("the system's menus show it"),
    ),
    (
        "integration.browser-extension",
        At(&[(Settings, &["extension-asks", "get-extension"])]),
    ),
    ("integration.url-scheme", Nowhere("other programs use it")),
    (
        "integration.focus-filter",
        Nowhere("the system's settings show it"),
    ),
    (
        "automation.shortcuts",
        Nowhere("the Shortcuts app shows them"),
    ),
    (
        "automation.command-line",
        Nowhere("it is used in a terminal"),
    ),
    (
        "settings.window",
        At(&[(
            Settings,
            &[
                "general",
                "language",
                "browsers",
                "apps",
                "rules",
                "advanced",
                "delete-data",
            ],
        )]),
    ),
    (
        "settings.store",
        At(&[(Settings, &["export-settings", "import-settings"])]),
    ),
    (
        "settings.shortcuts",
        At(&[(Settings, &["key-menu", "key-open-copied"])]),
    ),
    (
        "settings.first-run",
        At(&[
            (
                Welcome,
                &["default", "start-at-login", "inside-browsers", "done"],
            ),
            (Settings, &["show-welcome"]),
        ]),
    ),
    (
        "settings.support",
        At(&[
            (Settings, &["show-report", "feedback", "privacy"]),
            (TrayMenu, &["feedback"]),
        ]),
    ),
    (
        "distribution.packages",
        Nowhere("the installer is not a surface of the application"),
    ),
    (
        "distribution.trial",
        Shown::FreeMode(&["license", "store-choices", "trial", "start-trial"]),
    ),
    (
        "distribution.updates",
        At(&[(TrayMenu, &["updates"]), (Settings, &["updates"])]),
    ),
];

#[test]
fn every_feature_has_its_place_in_the_interface() {
    let features: Vec<&str> = FEATURES.iter().map(|feature| feature.key).collect();
    let mapped: Vec<&str> = MAP.iter().map(|(feature, _)| *feature).collect();
    assert_eq!(mapped, features, "the map follows the ledger");
    for (feature, shown) in MAP {
        let places = match shown {
            At(places) => places,
            Shown::FreeMode(keys) => {
                let free = Screen::new(Settings, samples::free_mode()).unwrap();
                let full = Screen::new(Settings, samples::content(Settings)).unwrap();
                for key in *keys {
                    let has = |screen: &Screen| {
                        screen
                            .frame()
                            .parts()
                            .iter()
                            .any(|part| part.key.as_str() == *key)
                    };
                    assert!(has(&free) && !has(&full), "{feature}: {key}");
                }
                continue;
            }
            Nowhere(why) => {
                assert!(!why.is_empty(), "{feature}");
                continue;
            }
        };
        assert!(!places.is_empty(), "{feature}");
        for (surface, keys) in *places {
            let screen = Screen::new(*surface, samples::content(*surface)).unwrap();
            let parts = screen.frame().parts();
            for key in *keys {
                assert!(
                    parts.iter().any(|part| part.key.as_str() == *key),
                    "{feature}: the {} has no {key}",
                    surface.name()
                );
            }
        }
    }
}

#[test]
fn both_editions_offer_a_trial_and_only_the_download_accepts_license_keys() {
    let direct = Screen::new(Settings, samples::direct_offer()).unwrap();
    let store = Screen::new(Settings, samples::free_mode()).unwrap();
    let has = |screen: &Screen, key: &str| {
        screen
            .frame()
            .parts()
            .iter()
            .any(|part| part.key.as_str() == key)
    };
    for key in ["trial", "start-trial"] {
        assert!(has(&direct, key), "{key}");
        assert!(has(&store, key), "{key}");
    }
    for key in ["purchase", "buy", "activate-license"] {
        assert!(has(&direct, key), "{key}");
    }
    assert!(!has(&store, "activate-license"));
    assert!(!has(&direct, "restore-purchase"));
}

/// What the picker says without a control of its own.
#[test]
fn the_picker_names_the_links_and_the_held_keys() {
    let Content::Picker(picker) = samples::content(Picker) else {
        panic!("the picker is described as one");
    };
    assert!(picker.link.is_some());
    assert!(samples::waiting().note.is_some());
    assert!(picker.held.len() >= 2);
    assert!(picker.actions.len() >= 2);
    for problem in [None, Some("Invalid address")] {
        let picker = samples::editing_with_buttons(problem);
        let screen = Screen::new(Picker, Content::Picker(picker)).unwrap();
        let parts = screen.frame().parts();
        for (key, enabled) in [("apply-link", problem.is_none()), ("cancel-edit", true)] {
            let part = parts.iter().find(|part| part.key.as_str() == key).unwrap();
            assert_eq!(part.enabled, enabled);
        }
    }
}

/// The shell gets the words of the search and of the warning sign.
#[test]
fn the_settings_supply_search_words_and_spoken_signs() {
    let Content::Form(form) = samples::content(Settings) else {
        panic!("the settings are a form");
    };
    let search = form.search.as_ref().unwrap();
    assert!(!search.label.is_empty() && !search.empty.is_empty());
    assert_eq!(form.find("boot")[0].row.key.as_str(), "start-at-login");
    let mut rows = form
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.rows);
    let warning = rows.find(|row| row.key.as_str() == "not-default").unwrap();
    let Control::Note { tone, spoken, .. } = &warning.control else {
        panic!("the status is a note");
    };
    assert_eq!(*tone, Tone::Warning);
    assert_eq!(spoken.as_deref(), Some("Warning"));
}
