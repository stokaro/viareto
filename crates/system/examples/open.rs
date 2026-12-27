//! Opens links in an installed browser or app, for the manual check of a
//! platform: `cargo run -p viareto-system --example open -- APP LINK...`
//!
//! `viareto-cli browsers` prints the identities. `--private`,
//! `--profile=IDENTITY`, `--new-window`, `--app-window`, `--background` and
//! `--argument=ARGUMENT` come before the app. Without links the browser only
//! starts.

use std::process::ExitCode;

use viareto_core::link::Link;
use viareto_core::ports::{Catalog as _, Launcher as _, Place};
use viareto_core::target::{AppId, OpenOptions, ProfileId};
use viareto_system::System;

fn main() -> ExitCode {
    let (switches, rest): (Vec<String>, Vec<String>) = std::env::args()
        .skip(1)
        .partition(|argument| argument.starts_with("--"));
    let Some((app, links)) = rest.split_first() else {
        eprintln!(
            "usage: open [--private] [--profile=IDENTITY] [--new-window] [--app-window] \
             [--background] [--argument=ARGUMENT]... APP [LINK...]"
        );
        return ExitCode::FAILURE;
    };
    let has = |name: &str| switches.iter().any(|switch| switch == name);
    let profile = switches
        .iter()
        .find_map(|switch| switch.strip_prefix("--profile="))
        .map(ProfileId::new);
    let system = System::default();
    let id = AppId::new(app.as_str());
    let browser = system
        .browsers()
        .unwrap_or_default()
        .into_iter()
        .find(|browser| browser.id == id);
    let place = match (browser, system.app(&id)) {
        (Some(browser), _) if has("--private") => Place::Private { browser },
        (Some(browser), _) => {
            if let Some(id) = profile.as_ref().filter(|id| !browser.takes_profile(id)) {
                eprintln!("{app} has no profile {id}");
                return ExitCode::FAILURE;
            }
            Place::Browser { browser, profile }
        }
        (None, Some(app)) => Place::app(app),
        (None, None) => {
            eprintln!("{app} is not installed");
            return ExitCode::FAILURE;
        }
    };
    let links: Result<Vec<Link>, _> = links.iter().map(|link| Link::parse(link)).collect();
    let links = match links {
        Ok(links) => links,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let options = OpenOptions {
        background: has("--background"),
        new_window: has("--new-window"),
        app_window: has("--app-window"),
        arguments: switches
            .iter()
            .filter_map(|switch| switch.strip_prefix("--argument="))
            .map(str::to_owned)
            .collect(),
    };
    match system.open(&place, &links, &options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{} after {} links", failure.error, failure.opened);
            ExitCode::FAILURE
        }
    }
}
