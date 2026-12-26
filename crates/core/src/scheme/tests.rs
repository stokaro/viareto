use std::time::UNIX_EPOCH;

use super::*;
use crate::named::NotFound;
use crate::ports::Utc;
use crate::ports::fake::{FakeSystem, app, browser, profile};
use crate::request::{Channel, Request};
use crate::target::{Family, ProfilesUnknown};

const PAGE: &str = "https%3A%2F%2Fexample.com%2F%3Fa%3D1%26b%3D2%23top";

fn read(text: &str) -> Result<Command, Refusal> {
    Command::read(&Link::parse(text).unwrap())
}

fn opening(text: &str) -> Opening {
    match read(text) {
        Ok(Command::Open(opening)) => opening,
        other => panic!("{text}: {other:?}"),
    }
}

/// Firefox, Chrome with two profiles, Safari, a terminal that takes web
/// links, the app of a service and an app that nobody has chosen.
fn system() -> FakeSystem {
    let system = FakeSystem::with_browsers();
    let mut terminal = browser("term", "Terminal", Family::Other);
    terminal.is_browser = false;
    system.browsers.borrow_mut().push(terminal);
    *system.apps.borrow_mut() = vec![app("slack", "Slack"), app("calculator", "Calculator")];
    *system.schemes.borrow_mut() = vec![("slack".to_owned(), "slack".into())];
    system
}

fn force_with(text: &str, settings: &Settings) -> Result<Force, Refusal> {
    opening(text).force(settings, &system(), Platform::Macos)
}

fn force(text: &str) -> Result<Force, Refusal> {
    force_with(text, &Settings::default())
}

fn target(parameters: &str) -> Result<Target, Refusal> {
    let text = format!("viareto:open?url={PAGE}&{parameters}");
    force(&text).map(|force| force.target.expect("an app was named"))
}

#[test]
fn a_command_opens_its_links() {
    for text in [
        "viareto:open?url=",
        "viareto://open?url=",
        "viareto://open/?url=",
        "viareto:///open?url=",
        "VIARETO:Open?url=",
    ] {
        let opening = opening(&format!("{text}{PAGE}"));
        assert_eq!(opening.links.len(), 1, "{text}");
        assert_eq!(
            opening.links[0].as_str(),
            "https://example.com/?a=1&b=2#top"
        );
        assert!(!opening.prompt && !opening.private && !opening.background);
    }
    let several = opening(
        "viareto:open?url=https://a.example/&url=http://b.example/&url=file:///tmp/a%2520b.html&background",
    );
    let links: Vec<&str> = several.links.iter().map(Link::as_str).collect();
    assert_eq!(
        links,
        [
            "https://a.example/",
            "http://b.example/",
            "file:///tmp/a%20b.html"
        ]
    );
    assert!(several.background);
}

#[test]
fn a_command_starts_the_browser() {
    for text in ["viareto:start", "viareto://start", "viareto://start/"] {
        assert_eq!(read(text), Ok(Command::Start), "{text}");
    }
    assert_eq!(
        read("viareto:start?app=firefox"),
        Err(Refusal::UnknownParameter("app".to_owned()))
    );
}

#[test]
fn a_switch_is_on_or_off() {
    for (value, expected) in [("", true), ("=1", true), ("=true", true), ("=0", false)] {
        let text = format!("viareto:open?url={PAGE}&prompt{value}");
        assert_eq!(opening(&text).prompt, expected, "{text}");
    }
    assert!(matches!(
        read(&format!("viareto:open?url={PAGE}&prompt=maybe")),
        Err(Refusal::NotYesOrNo { name: "prompt", .. })
    ));
}

#[test]
fn the_parts_of_viareto_say_who_they_are() {
    let by = |text: &str| opening(text).channel();
    assert_eq!(by(&format!("viareto:open?url={PAGE}")), Channel::UrlScheme);
    let from = |name: &str| format!("viareto:open?url={PAGE}&from={name}");
    assert_eq!(by(&from("extension")), Channel::Extension);
    assert_eq!(by(&from("share")), Channel::Share);
    for name in ["", "1", "click", "services", "Extension"] {
        assert_eq!(
            read(&from(name)),
            Err(Refusal::UnknownSender(name.to_owned())),
        );
    }
    // The text that extensions/browser/tests/address.test.js expects.
    let sent = opening(
        "viareto:open?url=https%3A%2F%2Fexample.com%2Fa%2520b%3Fx%3D1%26y%3D%C3%BC%23part&from=extension",
    );
    assert_eq!(
        sent.links[0],
        Link::parse("https://example.com/a%20b?x=1&y=ü#part").unwrap()
    );
    // The text that crates/platform-macos/src/share.rs expects.
    let shared = opening(
        "viareto:open?url=https%3A%2F%2Fexample.com%2F%3Fa%3D1%26b%3D%2B%23part&url=https%3A%2F%2Fb.example%2F%25C3%25BC&from=share",
    );
    let links = [
        "https://example.com/?a=1&b=+#part",
        "https://b.example/%C3%BC",
    ];
    assert_eq!(shared.links, links.map(|link| Link::parse(link).unwrap()));
    let twice = from("extension") + "&from=share";
    assert_eq!(read(&twice), Err(Refusal::Twice("from")));
}

#[test]
fn a_command_that_is_not_clear_is_refused() {
    let page = |rest: &str| format!("viareto:open?url={PAGE}{rest}");
    for (text, expected) in [
        (
            "viareto:".to_owned(),
            Refusal::UnknownCommand(String::new()),
        ),
        ("viareto:open".to_owned(), Refusal::NoLink),
        ("viareto:open?app=firefox".to_owned(), Refusal::NoLink),
        (page("&app=firefox&app=chrome"), Refusal::Twice("app")),
        (page("&prompt&prompt=0"), Refusal::Twice("prompt")),
        (page("&profile=Work"), Refusal::NeedsApp("profile")),
        (page("&private"), Refusal::NeedsApp("private")),
        (
            page("&app=chrome&private&profile=Work"),
            Refusal::PrivateProfile,
        ),
        (page("&app=chrome&prompt"), Refusal::PromptAndApp),
        (
            // The rest of a link that is not encoded.
            "viareto:open?url=https://example.com/?a=1&b=2".to_owned(),
            Refusal::UnknownParameter("b".to_owned()),
        ),
        // A page does not choose the mode, not even for its own link.
        (
            page("&mode=work"),
            Refusal::UnknownParameter("mode".to_owned()),
        ),
        (
            "viareto:open?url=https://example.com/#top".to_owned(),
            Refusal::Fragment,
        ),
        (
            format!("viareto:open?{}", "url=https://a.example/&".repeat(51)),
            Refusal::TooManyLinks,
        ),
    ] {
        assert_eq!(read(&text), Err(expected), "{text}");
    }
    assert!(matches!(
        read("viareto:open?url=example"),
        Err(Refusal::BadLink { .. })
    ));
}

#[test]
fn a_page_cannot_do_more_than_open_links() {
    // There is nothing but the two commands.
    for text in [
        "viareto:run?program=/bin/sh",
        "viareto:set?primary=firefox",
        "viareto:mode?name=work",
        "viareto:mode/set?name=work",
        "viareto:settings",
        "viareto://admin@open:80?url=https://example.com/",
        "viareto:open/../start",
        "viareto:--open-link",
    ] {
        assert!(
            matches!(read(text), Err(Refusal::UnknownCommand(_))),
            "{text}: {:?}",
            read(text)
        );
    }
    // Only web links and files of this computer are inside.
    for (inside, expected) in [
        (
            "viareto:open?url=https://example.com/",
            Some(Refusal::Nested),
        ),
        ("VIARETO:start", Some(Refusal::Nested)),
        (
            "ssh://example.com/",
            Some(Refusal::Scheme("ssh".to_owned())),
        ),
        (
            "ms-settings:defaultapps",
            Some(Refusal::Scheme("ms-settings".to_owned())),
        ),
        ("file://server/share/x.html", Some(Refusal::OtherComputer)),
        ("file:///%5C%5Cserver/x.html", Some(Refusal::OtherComputer)),
        ("file:///%2Fserver/x.html", Some(Refusal::OtherComputer)),
        ("javascript:alert(1)", None),
        ("data:text/html,x", None),
        ("/etc/passwd", None),
        ("--profile-directory=x", None),
        ("", None),
    ] {
        let encoded: String = url::form_urlencoded::byte_serialize(inside.as_bytes()).collect();
        let result = read(&format!("viareto:open?url={encoded}"));
        match expected {
            Some(expected) => assert_eq!(result, Err(expected), "{inside}"),
            None => assert!(
                matches!(result, Err(Refusal::BadLink { .. })),
                "{inside}: {result:?}"
            ),
        }
    }
}

#[test]
fn a_browser_gets_the_file_that_was_checked() {
    for text in [
        "file:////server/share/x.html",
        "file://///server/x.html",
        "file:/\\\\server/x.html",
        "file:///.//server/x.html",
        "file:///a/..//server/x.html",
        "file://localhost//server/x.html",
        "file:\\\\server\\x.html",
    ] {
        let encoded: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect();
        match read(&format!("viareto:open?url={encoded}")) {
            Ok(Command::Open(opening)) => {
                let link = opening.links[0].as_str();
                let path = link.strip_prefix("file:///").expect(link);
                assert!(!path.starts_with(['/', '\\']), "{text}: {link}");
            }
            other => assert_eq!(other, Err(Refusal::OtherComputer), "{text}"),
        }
    }
}

#[test]
fn a_browser_is_found_by_its_identity_or_its_name() {
    assert_eq!(target("app=chrome"), Ok(Target::browser("chrome")));
    assert_eq!(target("app=CHROME"), Ok(Target::browser("chrome")));
    assert_eq!(target("app=safari&profile"), {
        Err(Refusal::NotFound(NotFound::UnknownProfile {
            browser: "Safari".to_owned(),
            name: String::new(),
        }))
    });
    assert_eq!(
        target("app=Chrome&profile=Profile%201"),
        Ok(Target::profile("chrome", "Profile 1"))
    );
    assert_eq!(
        target("app=Chrome&profile=work"),
        Ok(Target::profile("chrome", "Profile 1"))
    );
    assert_eq!(
        target("app=firefox&private"),
        Ok(Target::private("firefox"))
    );
    assert_eq!(
        target("app=firefox&profile=Work"),
        Err(Refusal::NotFound(NotFound::UnknownProfile {
            browser: "Firefox".to_owned(),
            name: "Work".to_owned(),
        }))
    );
    assert!(matches!(
        target("app=safari&private"),
        Err(Refusal::NotFound(NotFound::CannotOpen { .. }))
    ));
}

#[test]
fn a_name_that_two_have_is_refused() {
    let system = system();
    let mut second = browser("firefox-beta", "Firefox", Family::Firefox);
    second.profiles = vec![profile("a", "Me"), profile("b", "Me")];
    system.browsers.borrow_mut().push(second);
    let find = |parameters: &str| {
        opening(&format!("viareto:open?url={PAGE}&{parameters}")).force(
            &Settings::default(),
            &system,
            Platform::Macos,
        )
    };
    // The identity of the first one is also the name of both.
    assert!(find("app=firefox").is_ok());
    system.browsers.borrow_mut()[0].id = "firefox-stable".into();
    assert_eq!(
        find("app=Firefox"),
        Err(Refusal::NotFound(NotFound::SeveralApps(
            "Firefox".to_owned()
        )))
    );
    assert!(matches!(
        find("app=firefox-beta&profile=me"),
        Err(Refusal::NotFound(NotFound::SeveralProfiles { .. }))
    ));
}

#[test]
fn a_profile_that_nobody_can_check_is_refused() {
    let system = system();
    system.browsers.borrow_mut()[1].profiles.clear();
    system.browsers.borrow_mut()[1].profiles_unknown = Some(ProfilesUnknown::NotPermitted);
    let opening = opening(&format!(
        "viareto:open?url={PAGE}&app=chrome&profile=Default"
    ));
    assert_eq!(
        opening.force(&Settings::default(), &system, Platform::Macos),
        Err(Refusal::NotFound(NotFound::ProfilesUnknown {
            browser: "Chrome".to_owned()
        }))
    );
}

#[test]
fn an_app_is_one_that_gets_links_anyway() {
    // The app of a service.
    assert_eq!(target("app=Slack"), Ok(Target::app("slack")));
    // It is installed, and nobody has sent links there.
    assert_eq!(
        target("app=calculator"),
        Err(Refusal::NotFound(NotFound::UnknownApp(
            "calculator".to_owned()
        )))
    );
    let mut settings = Settings::default();
    settings.apps.insert(
        "zoom".to_owned(),
        crate::settings::Use::Target(Target::app("calculator")),
    );
    let text = format!("viareto:open?url={PAGE}&app=Calculator");
    let force = force_with(&text, &settings).unwrap();
    assert_eq!(force.target, Some(Target::app("calculator")));
    // A path is only a name that nothing has.
    for path in [
        "/Applications/Calculator.app",
        "C:\\Windows\\System32\\cmd.exe",
        "../slack",
        "slack.app",
        "",
    ] {
        let encoded: String = url::form_urlencoded::byte_serialize(path.as_bytes()).collect();
        assert_eq!(
            target(&format!("app={encoded}")),
            Err(Refusal::NotFound(NotFound::UnknownApp(path.to_owned()))),
            "{path}"
        );
    }
    assert!(matches!(
        target("app=slack&private"),
        Err(Refusal::NotFound(NotFound::CannotOpen { .. }))
    ));
}

#[test]
fn only_a_browser_gets_a_file() {
    let file = "viareto:open?url=file:///tmp/run.command&app=";
    assert!(force(&format!("{file}firefox")).is_ok());
    for app in ["slack", "term"] {
        assert!(
            matches!(
                force(&format!("{file}{app}")),
                Err(Refusal::FileInApp { .. })
            ),
            "{app}"
        );
    }
    // One file among web links counts too.
    assert!(matches!(
        force("viareto:open?url=https://example.com/&url=file:///tmp/x&app=term"),
        Err(Refusal::FileInApp { .. })
    ));
    assert_eq!(
        force("viareto:open?url=https://example.com/&app=term")
            .unwrap()
            .target,
        Some(Target::browser("term"))
    );
}

#[test]
fn a_refusal_is_short_and_plain() {
    let long = "x".repeat(5000);
    let text = NotFound::UnknownApp(long).to_string();
    assert!(text.len() < 200, "{text}");
    let turned = NotFound::UnknownApp("a\u{202e}b\nc\u{200b}".to_owned()).to_string();
    assert!(turned.contains("\"abc\""), "{turned}");
}

#[test]
fn a_request_goes_where_the_command_says() {
    let system = system();
    let rules = crate::rules::Rules::compile(&[]);
    let settings = Settings::default();
    let now = settings.in_force(UNIX_EPOCH, &Utc);
    let router = crate::route::Router {
        settings: &settings,
        now: &now,
        rules: &rules,
        ports: system.ports(),
        platform: Platform::Macos,
        listener: None,
    };
    let opening = opening(&format!("viareto:open?url={PAGE}&app=chrome&profile=Work"));
    let mut request = Request::new(Channel::UrlScheme, opening.links.clone());
    request.force = opening.force(&settings, &system, Platform::Macos).unwrap();
    router.route(&request);
    assert_eq!(
        system.opened(),
        [(
            "Chrome (Work)".to_owned(),
            vec!["https://example.com/?a=1&b=2#top".to_owned()]
        )]
    );
}
