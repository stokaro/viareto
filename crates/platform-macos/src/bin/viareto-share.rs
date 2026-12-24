//! The program of the extension for the share menu. `cargo xtask bundle` puts
//! it into `Viareto.app`.

#[cfg(target_os = "macos")]
fn main() {
    std::process::exit(viareto_platform_macos::share::run());
}

/// The other systems have no such extension.
#[cfg(not(target_os = "macos"))]
fn main() {}
