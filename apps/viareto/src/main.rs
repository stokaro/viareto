//! The Viareto desktop application.
//!
//! This entry point stays thin: it starts the platform's shell and connects
//! it to the core. The shells are not built yet, so the program reports what
//! it would draw with and exits with a failure status, never pretending to
//! route a link.

use std::process::ExitCode;

use viareto_core::{PRODUCT_NAME, VERSION};
use viareto_ui_model::Surface;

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

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("{PRODUCT_NAME} {VERSION}");
            ExitCode::SUCCESS
        }
        Some("--help" | "-h") => {
            println!(
                "{PRODUCT_NAME} {VERSION}\n\n\
                 The desktop application is not built yet. Use viareto-cli for what exists:\n  \
                 viareto-cli features    what is planned and built on each platform\n  \
                 viareto-cli doctor      what this build can do on this system"
            );
            ExitCode::SUCCESS
        }
        _ => {
            let (toolkit, surfaces) = shell_report();
            let platform =
                viareto_system::host().map_or("an unsupported system", |host| host.name());
            eprintln!(
                "{PRODUCT_NAME} {VERSION} cannot route links yet.\n\
                 Platform: {platform}. Shell: {toolkit}. Surfaces built: {} of {}.\n\
                 See https://github.com/stokaro/viareto/issues/1 for the plan.",
                surfaces.len(),
                Surface::ALL.len()
            );
            ExitCode::from(NOT_BUILT)
        }
    }
}
