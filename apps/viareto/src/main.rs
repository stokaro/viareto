//! The Viareto desktop application.
//!
//! This entry point stays thin: it connects the platform's shell and the
//! system's links to the core. The shells are not built yet. A link that the
//! system passes on the command line takes the whole way without a window.
//! macOS passes links as events, which needs the shell.

// A click would open a console window otherwise.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod click;

use std::process::ExitCode;

use viareto_core::link::Link;
use viareto_core::ports::OPEN_SWITCH;
use viareto_core::{PRODUCT_NAME, VERSION};
use viareto_ui_model::Surface;

/// Runs without a window and opens the links of every click. The shells will
/// do this in the application with the tray icon.
const STAY_SWITCH: &str = "--resident";

/// The exit status of a build that cannot do what was asked yet.
const NOT_BUILT: u8 = 2;

#[cfg(target_os = "macos")]
use viareto_platform_macos as shell;

#[cfg(target_os = "linux")]
use viareto_platform_linux as shell;

#[cfg(windows)]
use viareto_platform_windows as shell;

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn shell_report() -> (&'static str, &'static [Surface]) {
    (shell::TOOLKIT, shell::surfaces())
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn shell_report() -> (&'static str, &'static [Surface]) {
    ("none", &[])
}

fn report(messages: &[String]) {
    for message in messages {
        eprintln!("viareto: {message}");
    }
}

fn open(links: &[String]) -> ExitCode {
    let outcome = click::arrived(links);
    report(&outcome.messages);
    if outcome.is_complete {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    // A link can have any character, and a text that is not one is passed
    // through as far as it can be read.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match arguments.split_first() {
        // Whatever follows is a link, never a switch.
        Some((first, links)) if first == OPEN_SWITCH && !links.is_empty() => open(links),
        Some((first, _)) if Link::from_argument(first).is_ok() => open(&arguments),
        Some((first, [])) if first == STAY_SWITCH => {
            report(&[click::stay(report)]);
            ExitCode::FAILURE
        }
        Some((first, _)) if first == "--version" || first == "-V" => {
            println!("{PRODUCT_NAME} {VERSION}");
            ExitCode::SUCCESS
        }
        Some((first, _)) if first == "--help" || first == "-h" => {
            println!(
                "{PRODUCT_NAME} {VERSION}\n\n\
                 Usage: viareto LINK...\n\n\
                 Opens each link where the rules say. The windows are not built yet; use viareto-cli\n\
                 for the settings and the rules:\n  \
                 viareto-cli features    what is planned and built on each platform\n  \
                 viareto-cli --help      every command"
            );
            ExitCode::SUCCESS
        }
        _ => {
            let (toolkit, surfaces) = shell_report();
            let platform =
                viareto_system::host().map_or("an unsupported system", |host| host.name());
            eprintln!(
                "{PRODUCT_NAME} {VERSION} has no windows yet.\n\
                 Platform: {platform}. Shell: {toolkit}. Surfaces built: {} of {}.\n\
                 See https://github.com/stokaro/viareto/issues/1 for the plan.",
                surfaces.len(),
                Surface::ALL.len()
            );
            ExitCode::from(NOT_BUILT)
        }
    }
}
