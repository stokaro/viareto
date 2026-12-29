//! The page Apps of the settings.

use viareto_core::ports::App;
use viareto_core::ports::fake::{app, slack};
use viareto_core::services::SERVICES;
use viareto_core::settings::Use;
use viareto_core::target::{ProfilesUnknown, Workspaces};
use viareto_ui_model::{FileDialog, FileUse};

use super::*;

const MEETING: &str = "https://zoom.us/j/81234567890";

fn chosen(key: &str) -> Change {
    Change::Chosen(key.into())
}

impl Bench {
    /// The settings at the page Apps, with Zoom, Slack and two programs for
    /// Telegram.
    fn services(platform: Platform) -> Bench {
        let install = |system: &FakeSystem| {
            let installed = [
                ("zoommtg", app("us.zoom", "zoom.us")),
                ("slack", app("com.slack", "Slack")),
                ("tg", app("telegram", "Telegram")),
                ("tg", app("telegram.desktop", "Telegram Desktop")),
            ];
            for (scheme, app) in installed {
                let taken = (scheme.to_owned(), app.id.clone());
                system.schemes.borrow_mut().push(taken);
                system.apps.borrow_mut().push(app);
            }
            let others = [app("chat", "Chat"), app("viareto", "Viareto")];
            system.apps.borrow_mut().extend(others);
        };
        let mut bench = Bench::started(platform, true, install, |settings| {
            settings.primary = Some(Target::browser("safari"));
        });
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("apps", Change::Pressed(Vec::new()));
        bench
    }

    /// The titles of the sections, with the names in them.
    fn groups(&self) -> Vec<(&str, Vec<&str>)> {
        let page = self
            .form()
            .pages
            .iter()
            .find(|page| page.key.as_str() == "apps");
        let sections = page.expect("the page is there").sections.iter();
        sections
            .map(|section| {
                let names = section.rows.iter().map(|row| row.label.as_str());
                (
                    section.title.as_deref().unwrap_or_default(),
                    names.collect(),
                )
            })
            .collect()
    }

    /// The labels of the choices for a service, and the chosen one.
    fn offered(&self, service: &str) -> (Vec<&str>, &str) {
        let Control::Choice { options, chosen } = &self.row(&format!("app/{service}")).control
        else {
            panic!("{service} has no choice");
        };
        let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
        let at = options
            .iter()
            .position(|option| Some(&option.key) == chosen.as_ref());
        let at = at.unwrap_or_else(|| panic!("{chosen:?} is not among {labels:?}"));
        let label = labels[at];
        (labels, label)
    }

    fn choice_for(&self, service: &str) -> Option<&Use> {
        self.app.settings().apps.get(service)
    }

    /// Chooses this program in the panel.
    fn find_app(&mut self, service: &str, name: &str) {
        self.set(&format!("app/{service}"), chosen("choose-app"));
        assert!(matches!(
            self.dialog(),
            Some(Dialog::File(FileDialog {
                purpose: FileUse::App,
                ..
            }))
        ));
        self.set(
            "app-file",
            Change::Files(vec![format!("/Applications/{name}.app").into()]),
        );
    }
}

#[test]
fn installed_apps_come_first() {
    let bench = Bench::services(Platform::Macos);
    let groups = bench.groups();
    assert_eq!(groups[0].0, "Installed Apps");
    assert_eq!(groups[0].1, ["Slack", "Telegram", "Zoom"]);
    assert_eq!(groups[1].0, "Services Without an App");
    assert!(groups[1].1.contains(&"Google Meet"));
    assert_eq!(groups[2].0, "Apps That Are Not Installed");
    assert!(groups[2].1.contains(&"Figma"));
    // The app of another platform is not there at all.
    let all: Vec<&str> = groups.iter().flat_map(|(_, names)| names.clone()).collect();
    assert!(!all.contains(&"Microsoft Store"), "{all:?}");
    assert_eq!(all.len(), SERVICES.len() - 1);

    let bench = Bench::services(Platform::Linux);
    let groups = bench.groups();
    assert!(!groups.iter().any(|(_, names)| names.contains(&"Figma")));
}

#[test]
fn a_service_offers_its_app_the_browsers_and_other_apps() {
    let bench = Bench::services(Platform::Macos);
    let (labels, now) = bench.offered("telegram");
    assert_eq!(now, "Telegram");
    assert_eq!(
        labels[..4],
        [
            "Telegram",
            "Like any other link",
            "Telegram Desktop",
            "Firefox"
        ]
    );
    assert!(labels.contains(&"Chrome (Work)") && labels.contains(&"Ask every time"));
    assert_eq!(labels.last(), Some(&"Another App…"));

    assert_eq!(bench.offered("zoom").1, "zoom.us");
    assert_eq!(bench.offered("figma").1, "Figma (not installed)");
    let (labels, now) = bench.offered("google-meet");
    assert_eq!(now, "Like any other link");
    assert_eq!(labels[0], "Like any other link");
    // A handler without a known workspace file cannot prove a sign-out.
    assert!(
        bench
            .row("app/slack")
            .problem
            .as_deref()
            .unwrap()
            .contains("the list of its workspaces cannot be read")
    );
    assert!(bench.row("app/zoom").help.is_none());
}

#[test]
fn a_choice_changes_where_the_links_open() {
    let mut bench = Bench::services(Platform::Macos);
    bench.click(&[MEETING]);
    bench.set("app/zoom", chosen("profile:chrome:Profile 1"));
    assert_eq!(bench.offered("zoom").1, "Chrome (Work)");
    bench.click(&[MEETING]);
    bench.set("app/zoom", chosen("off"));
    assert_eq!(bench.choice_for("zoom"), Some(&Use::Off));
    bench.click(&[MEETING]);
    bench.set("app/zoom", chosen("own"));
    assert_eq!(bench.choice_for("zoom"), Some(&Use::App));
    bench.click(&[MEETING]);
    let opened = bench.system.opened();
    let places: Vec<&str> = opened.iter().map(|(place, _)| place.as_str()).collect();
    assert_eq!(places, ["zoom.us", "Chrome (Work)", "Safari", "zoom.us"]);
    assert!(opened[0].1[0].starts_with("zoommtg:"));
    assert_eq!(opened[1].1, [MEETING]);

    // The second program for the same links gets them in its form, too.
    bench.set("app/telegram", chosen("app:telegram.desktop"));
    assert_eq!(bench.offered("telegram").1, "Telegram Desktop");
    bench.click(&["https://t.me/telegram"]);
    let (place, links) = bench.system.opened().pop().unwrap();
    assert_eq!(place, "Telegram Desktop");
    assert_eq!(links, ["tg://resolve?domain=telegram"]);
}

#[test]
fn any_app_can_take_the_links_of_a_service() {
    let mut bench = Bench::services(Platform::Macos);
    bench.find_app("google-meet", "Chat");
    let expected = Use::Target(Target::App(viareto_core::target::AppTarget {
        app: "chat".into(),
        workspace: None,
        label: Some("Chat".to_owned()),
        extra: viareto_core::target::Extra::new(),
    }));
    assert_eq!(bench.choice_for("google-meet"), Some(&expected));
    assert_eq!(bench.offered("google-meet").1, "Chat");
    assert_eq!(bench.dialog(), None);

    // The app of the service itself is its app, however it was found.
    bench.find_app("zoom", "zoom.us");
    assert_eq!(bench.offered("zoom").1, "zoom.us");

    // A browser is a browser.
    bench
        .system
        .apps
        .borrow_mut()
        .push(app("firefox", "Firefox"));
    bench.find_app("youtube", "Firefox");
    let firefox = Use::Target(Target::browser("firefox"));
    assert_eq!(bench.choice_for("youtube"), Some(&firefox));

    // The panel closes without a choice.
    bench.set("app/reddit", chosen("choose-app"));
    bench.act(Surface::Settings, Action::Dismissed);
    assert_eq!((bench.dialog(), bench.choice_for("reddit")), (None, None));
}

#[test]
fn an_app_that_cannot_be_used_changes_nothing() {
    let mut bench = Bench::services(Platform::Macos);
    for name in ["Viareto", "Nothing"] {
        bench.find_app("youtube", name);
        let Some(Dialog::Alert(alert)) = bench.dialog() else {
            panic!("{name}: {:?}", bench.dialog());
        };
        assert_eq!(alert.title, "This app cannot be used");
        bench.set("close", Change::Pressed(Vec::new()));
        assert_eq!(bench.choice_for("youtube"), None);
    }

    // The settings can close before the system has answered.
    bench.hold = true;
    bench.find_app("youtube", "Chat");
    bench.act(Surface::Settings, Action::Dismissed);
    bench.hold = false;
    for job in std::mem::take(&mut bench.held) {
        bench.run(job);
    }
    assert_eq!(bench.choice_for("youtube"), None);
}

#[test]
fn a_chosen_app_that_is_gone_is_shown_with_the_reason() {
    let mut bench = Bench::services(Platform::Macos);
    bench.find_app("youtube", "Chat");
    bench
        .system
        .apps
        .borrow_mut()
        .retain(|app: &App| app.id.as_str() != "chat");
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert_eq!(bench.offered("youtube").1, "Chat (not installed)");
    let problem = bench.row("app/youtube").problem.as_deref();
    assert!(problem.unwrap().contains("primary browser"), "{problem:?}");
}

const CHANNEL: &str = "https://acme.slack.com/archives/C07345NC8";

/// Slack is signed in to two workspaces.
fn with_workspaces() -> Bench {
    let mut bench = Bench::services(Platform::Macos);
    let signed_in = slack(&[("T1", "acme", "Acme"), ("T2", "other", "Other")]).workspaces;
    bench.sign_in(signed_in);
    bench
}

impl Bench {
    fn sign_in(&mut self, workspaces: Workspaces) {
        let mut apps = self.system.apps.borrow_mut();
        let slack = apps.iter_mut().find(|app| app.id.as_str() == "com.slack");
        slack.unwrap().workspaces = workspaces;
        drop(apps);
        // The settings look again when they open.
        self.act(Surface::Settings, Action::Dismissed);
        self.press(Surface::TrayMenu, "settings", &[]);
        self.set("apps", Change::Pressed(Vec::new()));
    }
}

#[test]
fn the_row_of_slack_names_its_workspaces() {
    let mut bench = with_workspaces();
    let about = |bench: &Bench| {
        let row = bench.row("app/slack");
        (row.help.clone(), row.problem.clone())
    };
    let help = "Signed in to Acme, Other. Links of other workspaces open in the browser.";
    assert_eq!(about(&bench), (Some(help.to_owned()), None));
    let (offered, chosen) = bench.offered("slack");
    assert_eq!(chosen, "Slack");
    assert!(offered.contains(&"Slack (Acme)") && offered.contains(&"Slack (Other)"));

    bench.sign_in(Workspaces::Known(Vec::new()));
    let (help, problem) = about(&bench);
    assert!(help.unwrap().contains("not signed in") && problem.is_none());
    bench.sign_in(Workspaces::Unknown(ProfilesUnknown::Unreadable));
    let (help, problem) = about(&bench);
    assert_eq!(help, None);
    assert!(
        problem
            .unwrap()
            .ends_with("the list of its workspaces cannot be read.")
    );
}

#[test]
fn one_workspace_can_take_the_links_of_slack() {
    let mut bench = with_workspaces();
    bench.set("app/slack", chosen("workspace:com.slack:T1"));
    assert_eq!(bench.offered("slack").1, "Slack (Acme)");
    let elsewhere = "https://other.slack.com/archives/C07345NC8";
    bench.click(&[CHANNEL]);
    bench.click(&[elsewhere]);
    let own = "slack://channel?team=T1&id=C07345NC8";
    let expected = [to("Slack (Acme)", &[own]), to("Safari", &[elsewhere])];
    assert_eq!(bench.opened(), expected);
    // The user signs out, and the choice stays with a reason.
    bench.sign_in(Workspaces::Known(Vec::new()));
    let problem = bench.row("app/slack").problem.clone().unwrap();
    assert!(
        problem.contains("it is not signed in to this workspace"),
        "{problem}"
    );
}

#[test]
fn selecting_an_application_holds_access_only_while_identifying_it() {
    let mut bench = Bench::services(Platform::Macos);
    bench.set("app/google-meet", chosen("choose-app"));
    let (choice, access) = panel_result("/Applications/Chat.app");
    bench.hold = true;
    bench.set("app-file", choice);
    let job = bench.held.pop().unwrap();
    assert!(matches!(job, Job::NameApp { .. }));
    assert!(access.upgrade().is_some());
    let outcome = bench.outcome(job);
    assert!(access.upgrade().is_none());
    bench.hold = false;
    bench.send(Message::Done(outcome));
    assert_eq!(bench.offered("google-meet").1, "Chat");
}
