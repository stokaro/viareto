//! The windows for the page in the Mac App Store, in one language. The browsers
//! are the ones that many people have. The sites, the rules and the profiles are
//! made up.

use viareto_core::ports::fake::{browser, profile};
use viareto_core::rules::SourceMatch;
use viareto_core::target::Family;

use super::*;

const HOME: &str = "Default";
const WORK: &str = "Profile 1";

struct Words {
    tag: &'static str,
    home: &'static str,
    work: &'static str,
    /// The rules, in this order: work, shopping, meetings, advertising.
    rules: [&'static str; 4],
}

const WORDS: [Words; 2] = [
    Words {
        tag: "en",
        home: "Personal",
        work: "Work",
        rules: ["Company sites", "Shopping", "News from mail", "Advertising"],
    },
    Words {
        tag: "ru",
        home: "Личный",
        work: "Работа",
        rules: ["Сайты компании", "Покупки", "Новости из почты", "Реклама"],
    },
];

fn rules(names: [&str; 4]) -> Vec<Rule> {
    let rule = |id: &str, name: &str, sites: &[&str], target: Target| {
        let mut rule = Rule::new(id, name, target);
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, sites)];
        rule
    };
    let [work, shop, news, ads] = names;
    let mut news = rule("news", news, &["news.example"], Target::browser("safari"));
    news.sources = vec![SourceMatch {
        app: "com.apple.mail".into(),
        label: Some("Mail".into()),
        extra: Default::default(),
    }];
    vec![
        rule(
            "work",
            work,
            &["intranet.example", "wiki.example", "tickets.example"],
            Target::profile("chrome", WORK),
        ),
        rule(
            "shop",
            shop,
            &["shop.example", "tickets-online.example"],
            Target::profile("chrome", HOME),
        ),
        news,
        rule("ads", ads, &["ads.example"], Target::Nothing),
    ]
}

/// One frame for each picture, in the order of the page in the store.
pub(crate) fn frames(tag: &str) -> Vec<(&'static str, Frame)> {
    let words = WORDS.iter().find(|words| words.tag == tag).unwrap();
    viareto_core::text::english(|| {
        let mut bench = Bench::started(
            Platform::Macos,
            true,
            |system| {
                *system.default_browser.borrow_mut() = stands(true, None);
                let mut chrome = browser("chrome", "Google Chrome", Family::Chromium);
                chrome.profiles = vec![profile(HOME, words.home), profile(WORK, words.work)];
                let mut browsers = vec![
                    browser("safari", "Safari", Family::Safari),
                    chrome,
                    browser("firefox", "Firefox", Family::Firefox),
                ];
                for browser in &mut browsers {
                    browser.path = format!("/Applications/{}.app", browser.name).into();
                }
                *system.browsers.borrow_mut() = browsers;
            },
            |settings| {
                settings.language = Some(tag.to_owned());
                settings.links.expand = true;
                settings.primary = Some(Target::Prompt);
                settings.alternative = Target::browser("safari");
                settings.rules = rules(words.rules);
            },
        );
        bench.click(&["https://www.example.com/articles/a-day-in-the-mountains"]);
        let picker = bench.picker.clone().expect("the picker asks");
        bench.press(Surface::TrayMenu, "settings", &[]);
        let mut page = |key: &'static str| {
            bench.set(key, Change::Pressed(Vec::new()));
            bench.options.clone().expect("the settings are open")
        };
        let (rules, browsers, links) = (page("rules"), page("browsers"), page("links"));
        bench.set("rules", Change::Pressed(Vec::new()));
        bench.set("rule-list", Change::Opened("rule:work".into()));
        let rule = bench.editor.clone().expect("the rule is open");
        vec![
            ("picker", picker),
            ("rules", rules),
            ("rule", rule),
            ("browsers", browsers),
            ("links", links),
        ]
    })
}

#[test]
fn the_pictures_for_the_store_have_the_same_windows_in_both_languages() {
    let names = |tag| frames(tag).into_iter().map(|(name, _)| name);
    assert!(names("en").eq(names("ru")));
    for words in &WORDS {
        let shown = format!("{:?}", frames(words.tag));
        for word in words.rules.into_iter().chain([words.home, words.work]) {
            assert!(shown.contains(word), "{word}");
        }
    }
}
