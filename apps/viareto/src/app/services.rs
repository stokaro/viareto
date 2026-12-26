//! The page Apps of the settings: where the links of each service open.

use viareto_core::choice::{self, Choice as Listed};
use viareto_core::feature::Platform;
use viareto_core::ports::{App, Place};
use viareto_core::services::{Refused, SERVICES, Service};
use viareto_core::settings::{Settings, Use};
use viareto_core::target::{AppId, Target, Workspaces};
use viareto_ui_model::{Choice, Control, Key, Row, Section};

use super::options::Edit;
use super::place;
use crate::work::Seen;

pub const APPS: &str = "apps";

/// Begins the key of a row. The service follows.
const APP: &str = "app";
/// The service's own app.
const OWN: &str = "own";
const OFF: &str = "off";

fn key(service: &Service) -> Key {
    Key::from(APP).part(service.key)
}

/// The service that a row is about.
pub fn find(row: &Key) -> Option<&'static Service> {
    SERVICES.iter().find(|service| key(service) == *row)
}

/// The apps that the user has chosen for services.
pub fn apps(settings: &Settings) -> impl Iterator<Item = AppId> {
    settings.apps.values().filter_map(|chosen| match chosen {
        Use::Target(Target::App(target)) => Some(target.app.clone()),
        _ => None,
    })
}

pub fn describe(settings: &Settings, seen: &Seen, platform: Platform) -> Vec<Section> {
    let (mut installed, mut without, mut missing) = (Vec::new(), Vec::new(), Vec::new());
    let mut services: Vec<&Service> = SERVICES
        .iter()
        .filter(|service| service.is_offered(platform))
        .collect();
    services.sort_by_key(|service| service.name.to_lowercase());
    for service in services {
        let group = if !service.has_app(platform) {
            &mut without
        } else if seen.apps_of(service).is_empty() {
            &mut missing
        } else {
            &mut installed
        };
        group.push(row(service, settings, seen, platform));
    }
    let groups = [
        (
            "Installed Apps",
            "Links to meetings, chats, documents and the like open in the app of the service. \
             Your own rules can come first.",
            installed,
        ),
        (
            "Services Without an App",
            "Viareto knows no desktop app that takes links of these services. You can still \
             choose where they open.",
            without,
        ),
        (
            "Apps That Are Not Installed",
            "The links open like any other until the app is installed.",
            missing,
        ),
    ];
    groups
        .into_iter()
        .filter(|(.., rows)| !rows.is_empty())
        .map(|(title, note, rows)| Section::new(rows).title(title).note(note))
        .collect()
}

/// What the page says about the workspaces of an app: a help, and a problem.
fn about_workspaces(app: &App) -> (Option<String>, Option<String>) {
    let names: Vec<&str> = app
        .workspaces
        .all()
        .iter()
        .map(|workspace| workspace.name.as_str())
        .collect();
    let help = match (&app.workspaces, &names[..]) {
        (Workspaces::Unknown(why), _) => {
            let problem = format!(
                "Links with the name of a workspace open in the browser, because {}.",
                Refused::Unknown(*why)
            );
            return (None, Some(problem));
        }
        (_, []) => "The app is not signed in to a workspace. The links open in the browser.".into(),
        (_, names) => format!(
            "Signed in to {}. Links of other workspaces open in the browser.",
            names.join(", ")
        ),
    };
    (Some(help), None)
}

/// The places for the links of a service: one workspace of its app, other
/// installed apps that take them, then the browsers.
fn list(service: &Service, settings: &Settings, seen: &Seen) -> Vec<Listed> {
    let others = seen.apps_of(service).iter().skip(1).map(|app| Listed {
        place: Place::app(app.clone()),
        name: app.name.clone(),
        letter: None,
        shown: true,
    });
    let own = seen.apps_of(service).first();
    own.into_iter()
        .flat_map(place::workspaces_of)
        .chain(others)
        .chain(choice::all(settings, &seen.browsers))
        .collect()
}

fn row(service: &Service, settings: &Settings, seen: &Seen, platform: Platform) -> Row {
    let own = seen.apps_of(service).first();
    let has_app = service.has_app(platform);
    let mut options = Vec::new();
    if let Some(app) = own {
        let place = Place::app(app.clone());
        options.push(Choice::new(OWN, &app.name).icon(place::icon(&place)));
    } else if has_app {
        options.push(Choice::new(
            OWN,
            format!("{} (not installed)", service.name),
        ));
    }
    options.push(Choice::new(OFF, "Like any other link"));

    let used = settings.apps.get(service.key).unwrap_or(&Use::App);
    let is_own = |target: &Target| match (target, own) {
        (Target::App(target), Some(own)) => target.app == own.id && target.workspace.is_none(),
        _ => false,
    };
    let (chosen, target) = match used {
        Use::App if has_app => (Some(OWN), None),
        Use::App | Use::Off => (Some(OFF), None),
        Use::Target(target) if is_own(target) => (Some(OWN), None),
        Use::Target(target) => (None, Some(target)),
    };
    let (places, place) = place::choices(&list(service, settings, seen), target, seen);
    options.extend(places);
    options.push(place::another_app());
    let mut row = Row::new(
        key(service),
        service.name,
        Control::Choice {
            options,
            chosen: chosen.map(Key::from).or(place),
        },
    );
    row.problem = target.and_then(|target| place::stored(target, seen).problem);
    if let (Some(OWN), Some(app)) = (chosen, own) {
        if service.has_workspaces() {
            (row.help, row.problem) = about_workspaces(app);
        } else if service.has_web_only_links() {
            row = row.help("The app cannot open every link. The others open in the browser.");
        }
    }
    row
}

/// What a choice in a row means. `None` for the one that is set already.
pub fn chosen(service: &Service, chosen: &Key, settings: &Settings, seen: &Seen) -> Option<Use> {
    match chosen.as_str() {
        OWN => Some(Use::App),
        OFF => Some(Use::Off),
        _ => place::chosen(&list(service, settings, seen), chosen).map(Use::Target),
    }
}

pub fn edit(service: &'static Service, chosen: Use) -> Edit {
    Box::new(move |settings| {
        settings.apps.insert(service.key.to_owned(), chosen);
    })
}
