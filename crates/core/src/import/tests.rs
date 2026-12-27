use super::*;
use crate::browsers::{EntryName, Origin};
use crate::ports::fake::{FakeSystem, app, browser, container, profile};
use crate::rules::file;
use crate::target::Family;

/// A computer with Safari, Chrome with two profiles, Firefox and Slack.
fn system() -> FakeSystem {
    let mut system = FakeSystem::default();
    let known = |key: &str| {
        Some(EntryName {
            key: key.to_owned(),
            from: Origin::Viareto,
            verified: true,
        })
    };
    let mut chrome = browser("com.google.Chrome", "Google Chrome", Family::Chromium);
    chrome.entry = known("chrome");
    chrome.profiles = vec![profile("Default", "Home"), profile("Profile 1", "Work")];
    let mut firefox = browser("org.mozilla.firefox", "Firefox", Family::Firefox);
    firefox.entry = known("firefox");
    firefox.data = Some("/Users/me/Library/Application Support/Firefox".into());
    firefox.profiles = vec![
        profile("Profiles/a.work", "Work"),
        container("Profiles/a.work", 7, "Banking", "green"),
    ];
    let safari = browser("com.apple.Safari", "Safari", Family::Safari);
    // Nobody has started it yet.
    let edge = browser("com.microsoft.edgemac", "Microsoft Edge", Family::Chromium);
    system.browsers = vec![chrome, firefox, safari, edge].into();
    system.apps = vec![app("com.tinyspeck.slackmacgap", "Slack")].into();
    system
}

fn import(tool: Tool, files: &[&str]) -> Result<Import, String> {
    let system = system();
    let files: Vec<Vec<u8>> = files.iter().map(|text| text.as_bytes().to_vec()).collect();
    let here = Here {
        browsers: &system.browsers.borrow(),
        catalog: &system,
        platform: Platform::Macos,
    };
    read(tool, &files, here)
}

/// One line for each rule: whether it is on, its conditions and its place.
fn lines(import: &Import) -> Vec<String> {
    let line = |rule: &Rule| {
        let sign = if rule.enabled { "+" } else { "-" };
        let matchers = rule.matchers.iter();
        let mut parts: Vec<String> = matchers
            .map(|matcher| format!("{} {}", matcher.kind.key(), matcher.values.join(" ")))
            .collect();
        parts.extend(
            rule.sources
                .iter()
                .map(|source| format!("from {}", source.app)),
        );
        let mut target = match &rule.target {
            Target::Browser(browser) => match &browser.profile {
                Some(profile) => format!("{}/{profile}", browser.browser),
                None => browser.browser.to_string(),
            },
            Target::Private(app) => format!("private {}", app.app),
            Target::App(app) => format!("app {}", app.app),
            Target::Prompt => "ask".to_owned(),
            other => format!("{other:?}"),
        };
        let options = [
            (rule.background, "behind"),
            (rule.new_window, "new"),
            (rule.app_window, "app window"),
        ];
        for (is_on, name) in options {
            if is_on {
                target.push_str(&format!(" {name}"));
            }
        }
        if !rule.launch.is_empty() {
            assert!(rule.waits_for_consent() && !rule.enabled);
            target.push_str(&format!(" with {:?}", rule.launch.arguments));
        }
        format!("{sign} {} -> {target}", parts.join(", "))
    };
    import.rules.iter().map(line).collect()
}

fn refused(import: &Import) -> Vec<(&str, &str)> {
    let refused = import.refused.iter();
    refused
        .map(|it| (it.name.as_str(), it.why.as_str()))
        .collect()
}

const FINICKY: &str = r#"
// ~/.finicky.js
const work = { name: "Google Chrome", profile: "Work" };
export default {
  defaultBrowser: "Safari",
  options: { hideIcon: true },
  rewrite: [{ match: "x.example/*", url: (url) => url }],
  handlers: [
    { match: ["a.example/*", "https://b.example/team/*"], browser: work },
    { match: finicky.matchHostnames(["c.example"]), browser: "Firefox:Work" },
    { match: /d\.example\/\d+/i, browser: { name: "org.mozilla.firefox", openInBackground: true } },
    {
      match: (url, { opener }) => opener?.name === "Mail",
      browser: "Firefox",
    },
    { match: ["e.example/*", (url) => true], browser: "Slack" },
    { match: "f.example/*", browser: "Orion" },
    { match: "g.example/*", browser: { name: "Google Chrome", args: ["--incognito"] } },
    { match: "h.example/*", browser: { name: "Google Chrome", args: ["--app=x"] } },
    { match: "i.example/*", browser: null },
    { match: "j.example/*", browser: ({ url }) => "Safari" },
    { match: "k.example/*", browser: "Google Chrome:Nobody" },
    { match: "*.l.example/*", browser: "/Applications/Firefox.app" },
    makeRule("m.example"),
  ],
};
"#;

#[test]
fn a_configuration_of_finicky_is_read_and_not_run() {
    let import = import(Tool::Finicky, &[FINICKY]).unwrap();
    assert_eq!(
        lines(&import),
        [
            "+ hostname a.example, prefix b.example/team/ -> com.google.Chrome/Profile 1",
            "+ hostname c.example -> org.mozilla.firefox/Profiles/a.work",
            r"+ regex (?i)d\.example/\d+ -> org.mozilla.firefox behind",
            "+ hostname e.example -> app com.tinyspeck.slackmacgap",
            "- hostname f.example -> Orion",
            "+ hostname g.example -> private com.google.Chrome",
            r#"- hostname h.example -> com.google.Chrome with ["--app=x"]"#,
            "+ hostname i.example -> Nothing",
            "- hostname k.example -> com.google.Chrome/Nobody",
            "+ domain l.example -> org.mozilla.firefox",
        ]
    );
    assert_eq!(import.rules[0].name, "a.example and 1 more");
    let refused = refused(&import);
    let names: Vec<_> = refused.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "Rewrite 1 (line 7)",
            "Rule 4 (lines 12 to 15)",
            "Rule 10 (line 21)",
            "Rule 13 (line 24)",
        ]
    );
    assert_eq!(refused[1].1, "the match in line 13 is a function");
    assert!(refused[2].1.contains("is a function"), "{refused:?}");
    let noted: Vec<_> = import.notes.keys().copied().collect();
    assert_eq!(noted, [3, 4, 6, 8, 9]);
    assert!(import.notes[&3][0].contains("the match in line 16 is a function"));
    assert!(import.notes[&4][0].contains("not on this computer"));
    assert!(import.notes[&6][0].contains("--app=x"));
    assert!(import.notes[&8][0].contains("no profile “Nobody”"));
    let primary = import.primary.unwrap();
    assert_eq!(primary.name, "Safari");
    assert!(primary.target.is_same(&Target::browser("com.apple.Safari")));
    assert_eq!(import.tool, Some(Tool::Finicky));
}

#[test]
fn the_rules_of_finickys_window_come_after_its_configuration() {
    let window = r#"{ "defaultBrowser": "Firefox", "defaultProfile": "Work", "rules": [
        { "match": ["o.example/*"], "browser": "Google Chrome", "profile": "Work" }
    ] }"#;
    let one = import(Tool::Finicky, &[window]).unwrap();
    let expected = "+ hostname o.example -> com.google.Chrome/Profile 1";
    assert_eq!(lines(&one), [expected]);
    assert_eq!(one.primary.unwrap().name, "Firefox (Work)");

    let both = import(Tool::Finicky, &[FINICKY, window]).unwrap();
    assert_eq!(lines(&both).last().unwrap(), expected);
    assert_eq!(both.primary.unwrap().name, "Safari");
    assert!(both.notes.contains_key(&9) && !both.notes.contains_key(&10));
}

#[test]
fn the_settings_of_browsers_are_read() {
    let content = r#"{
        "config_version": 2,
        "hidden_apps": ["/Applications/Safari.app/Contents/MacOS/Safari"],
        "hidden_profiles": ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome#Default"],
        "profile_order": [
            "/Applications/Firefox.app/Contents/MacOS/firefox#Work",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome#Profile 1"
        ],
        "default_profile": null,
        "rules": [
            { "source_app": null, "url_pattern": "**.a.example",
              "opener": { "profile": "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome#Profile 1", "incognito": false } },
            { "source_app": "com.tinyspeck.slackmacgap", "url_pattern": "",
              "opener": { "profile": "/Applications/Firefox.app/Contents/MacOS/firefox#Work", "incognito": true } },
            { "source_app": "", "url_pattern": "b.example/x/*", "opener": null },
            { "url_pattern": "c.example",
              "opener": { "profile": "/Applications/Firefox.app/Contents/MacOS/firefox#Work#Banking" } },
            { "url_pattern": "ftp://d.example", "source_app": "com.tinyspeck.slackmacgap", "opener": null },
            { "opener": null }
        ]
    }"#;
    let import = import(Tool::Browsers, &[content]).unwrap();
    assert_eq!(
        lines(&import),
        [
            "+ domain a.example -> com.google.Chrome/Profile 1",
            "+ from com.tinyspeck.slackmacgap -> private org.mozilla.firefox",
            r"+ regex (?i)^b\.example(?::\d+)?/x/[^/?#]*(?:\?[^#]*)?(?:#.*)?$ -> ask",
            "+ hostname c.example -> org.mozilla.firefox/Profiles/a.work#container=7",
        ]
    );
    assert_eq!(import.rules[1].name, "Links from Slack");
    assert_eq!(import.rules[2].name, "b.example/x/*");
    let refused = refused(&import);
    assert_eq!(refused.len(), 2);
    assert!(refused[0].1.contains("ftp:"), "{refused:?}");
    assert_eq!(refused[1], ("Rule 6", "it has no condition"));
    assert_eq!(import.primary.unwrap().target, Target::Prompt);
    assert_eq!(import.platform, Some(Platform::Macos));

    let list: Vec<_> = import
        .list
        .iter()
        .map(|it| (it.target.clone(), it.shown))
        .collect();
    let expected = [
        (
            Target::profile("org.mozilla.firefox", "Profiles/a.work"),
            true,
        ),
        (Target::profile("com.google.Chrome", "Profile 1"), true),
        (Target::profile("com.google.Chrome", "Default"), false),
        (Target::browser("com.apple.Safari"), false),
    ];
    assert_eq!(list, expected);
}

#[test]
fn a_file_of_another_system_finds_the_same_browsers() {
    let content = r#"{
        "default_profile": { "profile": "/usr/bin/google-chrome-stable#Default" },
        "rules": [
            { "url_pattern": "a.example", "opener": { "profile": "/usr/bin/firefox#Work" } },
            { "url_pattern": "b.example", "opener": { "profile": "org.mozilla.firefox#" } },
            { "url_pattern": "c.example", "opener": { "profile": "/usr/bin/vivaldi-stable#Default" } },
            { "url_pattern": "d.example", "opener": { "profile": "/usr/bin/nobody" } },
            { "url_pattern": "e.example", "opener": { "profile": "Microsoft Edge#Default" } }
        ]
    }"#;
    let import = import(Tool::Browsers, &[content]).unwrap();
    assert_eq!(import.platform, Some(Platform::Linux));
    assert_eq!(
        lines(&import),
        [
            "+ hostname a.example -> org.mozilla.firefox/Profiles/a.work",
            "+ hostname b.example -> org.mozilla.firefox",
            // The browser has the name of this system, for the day it comes.
            "- hostname c.example -> com.vivaldi.Vivaldi/Default",
            "- hostname d.example -> /usr/bin/nobody",
            "+ hostname e.example -> com.microsoft.edgemac",
        ]
    );
    assert_eq!(import.primary.unwrap().name, "Google Chrome (Home)");
}

#[test]
fn the_settings_of_browser_picker_are_read() {
    let content = r#"{
        "$schema": "https://example.com/schema.json",
        "SortBy": "Manual",
        // Its window allows comments.
        "BrowserList": [
            { "Id": "Mozilla Firefox", "Name": "Mozilla Firefox", "ManualOrder": 2, "Disabled": true,
              "Command": "\"C:\\Program Files\\Mozilla Firefox\\firefox.exe\"" },
            { "Id": "Google Chrome", "Name": "Google Chrome", "ManualOrder": 1 },
        ],
        "Defaults": [
            { "Type": "Hostname", "Pattern": "a.example", "Browser": "Google Chrome", "Profile": "Profile 1" },
            { "Type": "Default", "Pattern": "", "Browser": "Mozilla Firefox" },
            { "Type": "Prefix", "Pattern": "https://a.example/team", "Browser": "Mozilla Firefox", "PrivateMode": true },
            { "Type": "Contains", "Pattern": "/wiki/", "Browser": "Mozilla Firefox", "Profile": "profile:Work" },
            { "Type": "Regex", "Pattern": "^https://[a-z]+\\.b\\.example/", "Browser": "Google Chrome", "Arguments": "--new-window" },
            { "Type": "Folder", "Pattern": "C:\\Reports", "Browser": "Google Chrome" },
            { "Type": "Hostname", "Pattern": "", "Browser": "Google Chrome", "SourceApp": "ms-teams" },
            { "Type": "Hostname", "Pattern": "c.example", "Browser": "x", "Action": "ShowPicker" },
            { "Type": "Hostname", "Pattern": "d.example", "Browser": "x", "Action": "DoNothing" },
            { "Type": "Hostname", "Pattern": "e.example", "Browser": "Google Chrome", "Arguments": "--app=" },
            { "Type": "Hostname", "Pattern": "g.example", "Browser": "Google Chrome",
              "Arguments": "--lang=cs --user-agent=\"A \\ B\" --app=" },
            { "Type": "Hostname", "Pattern": "h.example", "Browser": "Mozilla Firefox", "Arguments": "--search=" },
            { "Type": "Hostname", "Pattern": "f.example", "Browser": "Mozilla Firefox", "Profile": "profile:Work/container:Bank" },
            { "Type": "Regex", "Pattern": "(?!a)b", "Browser": "Google Chrome" },
        ],
    }"#;
    let import = import(Tool::BrowserPicker, &[content]).unwrap();
    assert_eq!(
        lines(&import),
        [
            "+ from ms-teams.exe -> com.google.Chrome",
            r"+ regex ^[a-z]+\.b\.example/ -> com.google.Chrome new",
            "+ prefix a.example/team -> private org.mozilla.firefox",
            r"+ prefix C:\Reports\ -> com.google.Chrome",
            "+ domain a.example -> com.google.Chrome/Profile 1",
            "+ domain c.example -> ask",
            "+ domain d.example -> Nothing",
            "+ domain e.example -> com.google.Chrome app window",
            r#"- domain g.example -> com.google.Chrome app window with ["--lang=cs", "--user-agent=A \\ B"]"#,
            r#"- domain h.example -> org.mozilla.firefox with ["--search={link}"]"#,
            "- domain f.example -> org.mozilla.firefox/Profiles/a.work",
            "+ contains /wiki/ -> org.mozilla.firefox/Profiles/a.work",
        ]
    );
    assert!(import.rules[0].accept_likely_source);
    let refused = refused(&import);
    let names: Vec<_> = refused.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["(?!a)b"]);
    assert!(refused[0].1.contains("look-around"), "{refused:?}");
    assert_eq!(import.remarks.len(), 1);
    assert_eq!(import.primary.unwrap().name, "Firefox");
    let list: Vec<_> = import
        .list
        .iter()
        .map(|it| (it.target.clone(), it.shown))
        .collect();
    let expected = [
        (Target::browser("com.google.Chrome"), true),
        (Target::browser("org.mozilla.firefox"), false),
    ];
    assert_eq!(list, expected);
}

#[test]
fn a_file_of_another_kind_is_refused() {
    for tool in Tool::ALL {
        assert_eq!(Tool::from_key(tool.key()), Some(tool));
        for content in [
            "",
            "{}",
            "[]",
            "{",
            "export default makeConfig()",
            "\u{1}\u{2}",
        ] {
            assert!(import(tool, &[content]).is_err(), "{tool:?} {content:?}");
        }
    }
    let code = "export default { defaultBrowser: 'Safari', handlers: rules() }";
    let import = import(Tool::Finicky, &[code]).unwrap();
    assert_eq!(import.refused[0].name, "handlers (line 1)");
    let large = " ".repeat(MOST_BYTES + 1);
    assert!(
        self::import(Tool::Finicky, &[&large])
            .unwrap_err()
            .contains("4 MB")
    );
}

#[test]
fn a_file_says_which_router_it_is_of() {
    for (content, tool) in [
        (FINICKY, Some(Tool::Finicky)),
        (
            r#"{ "defaultBrowser": "Safari", "rules": [] }"#,
            Some(Tool::Finicky),
        ),
        (
            r#"{ "rules": [], "hidden_apps": [] }"#,
            Some(Tool::Browsers),
        ),
        (
            r#"{ "FirstTime": true, "Defaults": [] }"#,
            Some(Tool::BrowserPicker),
        ),
        (r#"{ "format": "viareto-rules", "rules": [] }"#, None),
        ("no file of a router", None),
    ] {
        assert_eq!(guess(content.as_bytes()), tool, "{content}");
    }
}

#[test]
fn the_same_import_adds_nothing_the_second_time() {
    let import = import(Tool::Finicky, &[FINICKY]).unwrap();
    let mut rules = Vec::new();
    assert_eq!(file::add(&mut rules, import.rules.clone()), 10);
    assert_eq!(file::add(&mut rules, import.rules), 0);
}

#[test]
fn the_order_of_the_other_router_comes_first() {
    let shown = |id: &str, shown, letter| Shown {
        target: Target::browser(id),
        shown,
        letter,
        launch: crate::target::Launch::default(),
        extra: crate::target::Extra::new(),
    };
    let mut settings = Settings {
        browsers: vec![shown("a", true, Some('a')), shown("b", true, Some('b'))],
        ..Settings::default()
    };
    take_list(
        &mut settings,
        &[shown("c", true, None), shown("b", false, None)],
    );
    let expected = [
        shown("c", true, None),
        shown("b", false, Some('b')),
        shown("a", true, Some('a')),
    ];
    assert_eq!(settings.browsers, expected);
}
