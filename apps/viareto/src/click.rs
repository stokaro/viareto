//! The way of a clicked link when no window is needed: hand it to the running
//! application, or read the settings, decide, open and report.
//!
//! A mistake in the settings or a missing service never keeps a link from
//! opening. It becomes a message.

use viareto_core::link::Link;
use viareto_core::ports::{HeldKeys as _, NoAutomations, NoScripts, Ports, ProcessClock};
use viareto_core::request::{Channel, Request};
use viareto_core::route::Router;
use viareto_core::rules::Rules;
use viareto_core::settings::{Settings, SettingsFile};
use viareto_system::handover::{self, Click, Resident, Sent};
use viareto_system::store::FileStore;
use viareto_system::{System, Web};

/// What the user has to know, and whether every link opened.
pub struct Outcome {
    pub messages: Vec<String>,
    pub is_complete: bool,
}

/// What the system says about the click that started this program.
fn seen(links: &[String]) -> Click {
    // The token is for one window, so only the click it came with has it.
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
    Click::new(links.to_vec(), &System::default().held(), token)
}

/// Opens the links of the click that started this program. The running
/// application does it, if there is one.
pub fn arrived(links: &[String]) -> Outcome {
    let click = seen(links);
    let sent = match handover::folder() {
        Ok(folder) => handover::send(&folder, &click),
        // Without a folder there is no running application either.
        Err(_) => Sent::NoResident,
    };
    match sent {
        Sent::Taken => Outcome {
            messages: Vec::new(),
            is_complete: true,
        },
        Sent::NoResident => open(&click),
        Sent::Refused(why) => {
            let mut outcome = open(&click);
            outcome.messages.insert(
                0,
                format!("the running Viareto did not take the link: {why}"),
            );
            outcome
        }
    }
}

/// Stays and opens the links of every click. Returns why it ended.
pub fn stay(report: fn(&[String])) -> String {
    let started = handover::folder().and_then(|folder| Resident::start(&folder));
    match started {
        Ok(Some(resident)) => resident
            .run(move |click| report(&open(&click).messages))
            .to_string(),
        Ok(None) => "another Viareto is running".to_owned(),
        Err(error) => error.to_string(),
    }
}

/// The services of the system for this click.
#[cfg(target_os = "linux")]
fn system(click: &Click) -> System {
    System::default().with_activation_token(click.activation_token.clone())
}

#[cfg(not(target_os = "linux"))]
fn system(_: &Click) -> System {
    System::default()
}

fn open(click: &Click) -> Outcome {
    let mut messages = Vec::new();
    let (mut files, mut links) = (Vec::new(), Vec::new());
    for argument in &click.links {
        match Link::from_argument(argument) {
            Ok(link) if link.is_file() => files.push(link),
            Ok(link) => links.push(link),
            Err(error) => messages.push(format!("{argument}: {error}")),
        }
    }
    let mut is_complete = messages.is_empty();
    let Some(platform) = viareto_system::host() else {
        messages.push("this system is not supported".to_owned());
        return Outcome {
            messages,
            is_complete: false,
        };
    };
    let settings = settings(&mut messages);
    let rules = Rules::compile(&settings.rules);
    let system = system(click);
    let router = Router {
        settings: &settings,
        rules: &rules,
        ports: Ports {
            catalog: &system,
            launcher: &system,
            automations: &NoAutomations,
            session: &system,
            network: &Web::default(),
            scripts: &NoScripts,
            clock: &ProcessClock::default(),
        },
        platform,
        listener: None,
    };
    for (channel, links) in [(Channel::Click, links), (Channel::File, files)] {
        if links.is_empty() {
            continue;
        }
        let count = links.len();
        let mut request = Request::new(channel, links);
        request.keys = click.keys();
        let mut report = router.route(&request);
        let mut opened = report.opened.len();
        messages.append(&mut report.notices);
        if let Some(question) = report.question {
            let mut report = router.open_without_picker(question);
            opened += report.opened.len();
            messages.append(&mut report.notices);
        }
        is_complete &= opened == count;
    }
    Outcome {
        messages,
        is_complete,
    }
}

fn settings(messages: &mut Vec<String>) -> Settings {
    match FileStore::standard() {
        Ok(store) => {
            let (file, problem) = SettingsFile::open(store);
            messages.extend(problem);
            file.settings().clone()
        }
        Err(error) => {
            messages.push(format!("the settings cannot be read: {error}"));
            Settings::default()
        }
    }
}
