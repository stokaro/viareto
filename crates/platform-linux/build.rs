//! Compiles gtk4-layer-shell into the shell. `docs/decisions/layer-shell.md`
//! says why it is not a library of the system.

/// The release that `vendor/gtk4-layer-shell` has.
#[cfg(target_os = "linux")]
const VERSION: [&str; 3] = ["1", "3", "0"];

#[cfg(target_os = "linux")]
fn main() {
    use std::env;
    use std::path::{Path, PathBuf};

    let vendor = Path::new("vendor/gtk4-layer-shell");
    println!("cargo::rerun-if-changed={}", vendor.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets it"));
    let library = |name: &str| {
        let found = pkg_config::Config::new().cargo_metadata(false).probe(name);
        found.unwrap_or_else(|error| panic!("{error}"))
    };
    let variable = |package: &str, name: &str| {
        pkg_config::get_variable(package, name).unwrap_or_else(|error| panic!("{error}"))
    };
    let mut build = cc::Build::new();
    build.include(vendor).include(&out);
    for name in ["gtk4-wayland", "wayland-client"] {
        build.includes(library(name).include_paths);
    }
    for name in [
        "gtk4-layer-shell",
        "layer-surface",
        "libwayland-shim",
        "registry",
        "stolen-from-libwayland",
        "xdg-surface-server",
    ] {
        build.file(vendor.join(name).with_extension("c"));
    }
    // GTK's development files need these two packages.
    let scanner = variable("wayland-scanner", "wayland_scanner");
    let protocols = PathBuf::from(variable("wayland-protocols", "pkgdatadir"));
    for (name, protocol) in [
        (
            "wlr-layer-shell-unstable-v1",
            vendor.join("wlr-layer-shell-unstable-v1.xml"),
        ),
        (
            "xdg-shell",
            protocols.join("stable/xdg-shell/xdg-shell.xml"),
        ),
        (
            "ext-session-lock-v1",
            protocols.join("staging/ext-session-lock/ext-session-lock-v1.xml"),
        ),
    ] {
        let code = out.join(format!("{name}.c"));
        generate(
            &scanner,
            "client-header",
            &protocol,
            &out.join(format!("{name}-client.h")),
        );
        generate(&scanner, "private-code", &protocol, &code);
        build.file(code);
    }
    for (name, number) in ["MAJOR", "MINOR", "MICRO"].into_iter().zip(VERSION) {
        build.define(&format!("GTK_LAYER_SHELL_{name}"), number);
    }
    build.compile("viareto_layer_shell");
    // After the archive, so that its functions come before those of the system.
    println!("cargo::rustc-link-lib=wayland-client");
}

#[cfg(target_os = "linux")]
fn generate(scanner: &str, kind: &str, protocol: &std::path::Path, to: &std::path::Path) {
    let mut command = std::process::Command::new(scanner);
    let status = command.arg(kind).arg(protocol).arg(to).status();
    let is_done = status.as_ref().is_ok_and(std::process::ExitStatus::success);
    assert!(
        is_done,
        "{scanner} {kind} {}: {status:?}",
        protocol.display()
    );
}

#[cfg(not(target_os = "linux"))]
fn main() {}
