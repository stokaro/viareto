//! The way of a clicked link when no window is needed: hand it to the running
//! application, or read the settings, decide, open and report.
//!
//! A mistake in the settings or a missing service never keeps a link from
//! opening. It becomes a message.

use std::time::SystemTime;

use viareto_core::history;
use viareto_core::ports::{HeldKeys as _, Ports, ProcessClock, SourceApps as _};
use viareto_core::rules::file;
use viareto_core::say;
use viareto_core::settings::{Settings, SettingsFile};
use viareto_core::trial;
use viareto_script::Scripts;
use viareto_system::handover::{self, Click, Sent};
#[cfg(not(sells))]
use viareto_system::handover::{About, Resident};
use viareto_system::store::FileStore;
use viareto_system::{BriefClipboard, Surroundings, System, Web};

use crate::work::{self, Arrival};

/// What the user has to know, and whether every link opened.
pub struct Outcome {
    pub messages: Vec<String>,
    pub is_complete: bool,
}

/// What the system says about the click that started this program.
pub fn seen(links: &[String]) -> Click {
    // The token is for one window, so only the click it came with has it.
    let token = viareto_system::activation_token();
    let system = System::default();
    // The keys come first: the user lets go of them soon.
    let keys = system.held();
    let source = system.source(None);
    // An app that the user has just clicked in passes a token on.
    let is_awaited = token.is_some() || system.is_awaited(None, &source);
    Click::new(links.to_vec(), &keys, source, token).awaited(is_awaited)
}

/// Offers a click to the application that runs.
pub fn hand_over(click: &Click) -> Sent {
    match handover::folder() {
        Ok(folder) => handover::send(&folder, click),
        // Without a folder there is no running application either.
        Err(_) => Sent::NoResident,
    }
}

/// Opens the links here, unless the application has taken them.
pub fn settle(click: &Click, sent: Sent) -> Outcome {
    match sent {
        Sent::Taken => Outcome {
            messages: Vec::new(),
            is_complete: true,
        },
        Sent::NoResident => open(click),
        Sent::Refused(why) => {
            let mut outcome = open(click);
            outcome.messages.insert(0, say!("start-missed", why = why));
            outcome
        }
    }
}

/// Stays and opens the links of every click. Returns why it ended.
#[cfg(not(sells))]
pub fn stay(report: fn(&[String])) -> String {
    let started = handover::folder().and_then(|folder| Resident::start(&folder));
    match started {
        Ok(Some(resident)) => resident
            .without_windows()
            .run(move |click| {
                // The settings are read again for every link here.
                if click.about == About::Links {
                    report(&open(&click).messages);
                }
            })
            .to_string(),
        Ok(None) => say!("start-another"),
        Err(error) => error.to_string(),
    }
}

/// The services of the system for one click. The token lets the browser come
/// to the front.
#[cfg(target_os = "linux")]
pub fn system(token: Option<String>) -> System {
    System::default().with_activation_token(token)
}

#[cfg(not(target_os = "linux"))]
pub fn system(_: Option<String>) -> System {
    System::default()
}

fn open(click: &Click) -> Outcome {
    let mut messages = Vec::new();
    let Some(platform) = viareto_system::host() else {
        messages.push(say!("start-unsupported"));
        return Outcome {
            messages,
            is_complete: false,
        };
    };
    let settings = settings(&mut messages);
    let system = system(click.activation_token.clone());
    let ports = Ports {
        catalog: &system,
        launcher: &system,
        automations: &system,
        clipboard: &BriefClipboard,
        session: &system,
        titles: &system,
        network: &Web::default(),
        scripts: &Scripts,
        clock: &ProcessClock::default(),
    };
    // Whoever opens such a file wants to see what is in it first, and that
    // takes a window.
    let (rules, mut texts): (Vec<String>, Vec<String>) = click
        .links
        .iter()
        .cloned()
        .partition(|text| file::path_of(text).is_some());
    for file in &rules {
        messages.push(say!("start-rules", file = file));
    }
    trial::take(&mut texts, &click.source, &Surroundings::standard());
    let arrival = Arrival {
        texts,
        channel: click.channel,
        keys: click.keys(),
        source: click.source.clone(),
        force: click.force.clone(),
        clicked: click.is_awaited,
        held: None,
    };
    let at = SystemTime::now();
    let mut routed = work::route(
        arrival,
        &settings,
        (at, &system),
        ports,
        platform,
        None,
        edition(),
    );
    messages.append(&mut routed.messages);
    let mut is_complete = routed.is_complete() && rules.is_empty();
    if let Some(question) = routed.question {
        let now = settings.in_force(at, &system);
        let mut opened = work::answer(question, None, &settings, &now, ports, platform, None);
        messages.append(&mut opened.messages);
        is_complete &= opened.is_complete();
        routed.opened.append(&mut opened.opened);
    }
    if settings.history.keep && !routed.opened.is_empty() {
        let kept = FileStore::standard()
            .and_then(|store| history::add(&store, SystemTime::now(), &routed.opened));
        if let Err(error) = kept {
            messages.push(say!("start-history", error = error.to_string()));
        }
    }
    Outcome {
        messages,
        is_complete,
    }
}

/// No application runs that could know it.
#[cfg(not(sells))]
fn edition() -> crate::edition::Edition {
    crate::edition::Edition::Full
}

#[cfg(sells)]
fn edition() -> crate::edition::Edition {
    crate::desktop::sale::known(SystemTime::now())
}

fn settings(messages: &mut Vec<String>) -> Settings {
    match FileStore::standard() {
        Ok(store) => {
            let (file, problem) = SettingsFile::open(store);
            messages.extend(problem);
            file.settings().clone()
        }
        Err(error) => {
            messages.push(say!("start-settings", error = error.to_string()));
            Settings::default()
        }
    }
}
