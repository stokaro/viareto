//! The Viareto desktop application.
//!
//! This entry point stays thin: it connects the platform's shell and the
//! system's links to the core. On macOS and Linux it runs as an application
//! with a menu and the picker. The shell for Windows is not built yet, and
//! there a link that the system passes on the command line takes the whole
//! way without a window.

// A click would open a console window otherwise.
#![cfg_attr(windows, windows_subsystem = "windows")]

// The application is the same on every system, but Windows has no shell that
// runs it so far.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
mod app;
mod click;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod desktop;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod start;
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
mod work;

use std::process::ExitCode;

use viareto_core::link::Link;
use viareto_core::ports::{OPEN_SWITCH, STAY_SWITCH};
use viareto_core::{PRODUCT_NAME, VERSION};

fn report(messages: &[String]) {
    for message in messages {
        eprintln!("viareto: {message}");
    }
}

fn open(links: &[String]) -> ExitCode {
    let click = click::seen(links);
    let sent = click::hand_over(&click);
    // Without an application this program becomes it, as on macOS. A rule may
    // want to ask, and that takes a window.
    #[cfg(target_os = "linux")]
    if sent == viareto_system::handover::Sent::NoResident && start::has_display() {
        return start::for_click(&click);
    }
    finish(&click::settle(&click, sent))
}

fn finish(outcome: &click::Outcome) -> ExitCode {
    report(&outcome.messages);
    if outcome.is_complete {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Starts with the session, without a window.
fn stay() -> ExitCode {
    #[cfg(target_os = "linux")]
    if start::has_display() {
        return start::with_session();
    }
    report(&[click::stay(report)]);
    ExitCode::FAILURE
}

/// The user started the program.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn run() -> ExitCode {
    start::by_user()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn run() -> ExitCode {
    let platform = viareto_system::host().map_or("an unsupported system", |host| host.name());
    eprintln!(
        "{PRODUCT_NAME} {VERSION} has no windows on {platform} yet.\n\
         See https://github.com/stokaro/viareto/issues/1 for the plan."
    );
    /// The exit status of a build that cannot do what was asked yet.
    const NOT_BUILT: u8 = 2;
    ExitCode::from(NOT_BUILT)
}

const WITHOUT_LINK: &str = if cfg!(any(target_os = "macos", target_os = "linux")) {
    "Without a link it starts the application, or shows the settings of the one that runs."
} else {
    "The windows are not built yet on this system."
};

fn main() -> ExitCode {
    // A link can have any character, and a text that is not one is passed
    // through as far as it can be read.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match arguments.split_first() {
        None => run(),
        // The list of apps of a Linux desktop starts the same command as a
        // click, without a link.
        Some((first, [])) if first == OPEN_SWITCH => run(),
        // Whatever follows is a link, never a switch.
        Some((first, links)) if first == OPEN_SWITCH => open(links),
        Some((first, _)) if Link::from_argument(first).is_ok() => open(&arguments),
        Some((first, [])) if first == STAY_SWITCH => stay(),
        Some((first, _)) if first == "--version" || first == "-V" => {
            println!("{PRODUCT_NAME} {VERSION}");
            ExitCode::SUCCESS
        }
        Some((first, _)) if first == "--help" || first == "-h" => {
            println!(
                "{PRODUCT_NAME} {VERSION}\n\n\
                 Usage: viareto [LINK...]\n\n\
                 Opens each link where the rules say. {WITHOUT_LINK}\n\n\
                 The settings and the rules on the command line:\n  \
                 viareto-cli features    what is planned and built on each platform\n  \
                 viareto-cli --help      every command"
            );
            ExitCode::SUCCESS
        }
        Some((first, _)) => {
            report(&[format!("{first} is no link; see viareto --help")]);
            ExitCode::FAILURE
        }
    }
}
