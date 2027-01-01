//! The Viareto desktop application.
//!
//! This entry point stays thin: it connects the platform's shell and the
//! system's links to the core. It runs as an application with a menu and the
//! picker. Where no window can be shown, a link that the system passes on the
//! command line takes the whole way without one.

// A click would open a console window otherwise.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "macos")]
mod calls;
mod click;
mod crash;
mod desktop;
mod edition;
#[cfg(any(windows, test))]
mod incoming;
#[cfg(windows)]
mod leave;
mod pages;
#[cfg(target_os = "linux")]
mod share;
#[cfg(any(test, sells))]
mod shop;
mod start;
#[cfg(any(test, paddle))]
mod updates;
mod work;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

use viareto_core::link::Link;
use viareto_core::ports::OPEN_SWITCH;
#[cfg(not(sells))]
use viareto_core::ports::STAY_SWITCH;
#[cfg(target_os = "linux")]
use viareto_core::ports::{BUS_SWITCH, SHARE_SWITCH};
#[cfg(windows)]
use viareto_core::ports::{LEAVE_SWITCH, UPDATE_SWITCH};
use viareto_core::{PRODUCT_NAME, VERSION, say};

/// The command to register, as it was at the start. On Linux a
/// packaged shell registers the launcher. While a package replaces
/// a file, Linux appends " (deleted)" to its name.
fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let own = std::env::current_exe().unwrap_or_default();
        #[cfg(target_os = "linux")]
        let own = viareto_system::linux_program(own);
        own
    })
}

fn report(messages: &[String]) {
    for message in messages {
        const PREFIX: &str = "viareto:";
        eprintln!("{PREFIX} {message}");
    }
}

fn open(links: &[String]) -> ExitCode {
    deliver(&click::seen(links))
}

fn deliver(click: &viareto_system::handover::Click) -> ExitCode {
    let sent = click::hand_over(click);
    // Without an application this program becomes it, as on macOS. A rule may
    // want to ask, and that takes a window.
    #[cfg(not(target_os = "macos"))]
    if sent == viareto_system::handover::Sent::NoResident && start::has_display() {
        return start::for_click(click);
    }
    finish(&click::settle(click, sent))
}

fn finish(outcome: &click::Outcome) -> ExitCode {
    report(&outcome.messages);
    if outcome.is_complete {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Starts with the session, without a window. The edition that a store sells
/// has no such way: macOS starts the application itself, and this one would
/// take the clicks without asking what the user has bought.
#[cfg(not(sells))]
fn stay() -> ExitCode {
    #[cfg(not(target_os = "macos"))]
    if start::has_display() {
        return start::with_session();
    }
    report(&[click::stay(report)]);
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    // The isolated Qt startup check has no settings, links or resident.
    // A build with both shells can check Qt while still opening GTK windows.
    #[cfg(all(target_os = "linux", feature = "plasma"))]
    if std::env::args_os()
        .skip(1)
        .eq([viareto_platform_kde::CHECK_DISPLAY])
    {
        return viareto_platform_kde::check_display();
    }
    program();
    crash::note();
    viareto_core::text::use_numbers(&viareto_system::RegionalNumbers);
    let languages = viareto_system::languages();
    viareto_core::text::speak(viareto_core::text::best(
        languages.iter().map(String::as_str),
    ));
    viareto_system::store::read_browsers();
    #[cfg(windows)]
    if let Some(result) = incoming::activation() {
        return match result {
            Ok(click) => deliver(&click),
            Err(message) => {
                report(&[message]);
                ExitCode::FAILURE
            }
        };
    }
    // A link can have any character, and a text that is not one is passed
    // through as far as it can be read.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match arguments.split_first() {
        None => start::by_user(),
        // The list of apps of a Linux desktop starts the same command as a
        // click, without a link.
        Some((first, [])) if first == OPEN_SWITCH => start::by_user(),
        // Whatever follows is a link, never a switch.
        Some((first, links)) if first == OPEN_SWITCH => open(links),
        Some((first, _)) if Link::from_argument(first).is_ok() => open(&arguments),
        #[cfg(not(sells))]
        Some((first, [])) if first == STAY_SWITCH => stay(),
        #[cfg(target_os = "linux")]
        Some((first, [])) if first == BUS_SWITCH => start::by_bus(),
        #[cfg(target_os = "linux")]
        Some((first, rest)) if first == SHARE_SWITCH => share::share(rest),
        #[cfg(windows)]
        Some((first, [settings])) if first == LEAVE_SWITCH => leave::leave(settings),
        #[cfg(windows)]
        Some((first, [])) if first == UPDATE_SWITCH => leave::make_room(),
        Some((first, _)) if first == "--version" || first == "-V" => {
            println!("{PRODUCT_NAME} {VERSION}");
            ExitCode::SUCCESS
        }
        Some((first, _)) if first == "--help" || first == "-h" => {
            println!("{PRODUCT_NAME} {VERSION}\n\n{}", say!("start-help"));
            ExitCode::SUCCESS
        }
        Some((first, _)) => {
            report(&[say!("start-argument", argument = first)]);
            ExitCode::FAILURE
        }
    }
}
