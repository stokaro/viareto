//! Links the Plasma shell's QML and gives the program on Windows its icon,
//! description and manifest.
//! WinUI finds its classes in the manifest, and the messages of Windows their
//! present look.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A Mac bundle can follow a plain build in the same target directory.
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    // Only the edition for the Mac App Store has a free mode. The feature alone
    // is not enough: without the adapter nobody could buy the rest, and tests
    // with all features need the ordinary application.
    println!("cargo::rustc-check-cfg=cfg(sells)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo::rerun-if-env-changed=VIARETO_STORE_KIT");
        if cfg!(feature = "mac-app-store") && env::var_os("VIARETO_STORE_KIT").is_some() {
            println!("cargo::rustc-cfg=sells");
        }
        link_actions();
    }
    // CXX-Qt's initialization archives refer to one another. Its linker
    // option applies to the shell's own tests only, so repeat it here.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") && cfg!(feature = "plasma") {
        println!("cargo::rustc-link-arg=-fuse-ld=lld");
    }
    describe("viareto", "Viareto", Some("windows/Viareto.ico"));
    // The build script of the shell says where the file is. Without the files
    // of WinUI there is none, and the program works without windows.
    if let Ok(manifest) = env::var("DEP_VIARETO_WINDOWS_RUNTIME_MANIFEST") {
        println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
        // The application tests that draw the translated windows use WinUI too.
        println!("cargo::rustc-link-arg-tests=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-tests=/MANIFESTINPUT:{manifest}");
    }
}

/// Only the sandbox bundle supplies an App Intents object, and only the one for
/// the store the adapter for StoreKit. They must not reach the CLI, the tests or
/// the ordinary application's extension.
fn link_actions() {
    println!("cargo::rerun-if-env-changed=VIARETO_APP_INTENTS");
    println!("cargo::rerun-if-env-changed=VIARETO_SWIFT_RUNTIME");
    if let Ok(object) = env::var("VIARETO_APP_INTENTS") {
        let runtime = env::var("VIARETO_SWIFT_RUNTIME").expect("Swift libraries for App Intents");
        println!("cargo::rerun-if-changed={object}");
        for argument in [
            &object,
            &format!("-L{runtime}"),
            "-L/usr/lib/swift",
            "-Wl,-framework,AppIntents",
        ] {
            println!("cargo::rustc-link-arg-bin=viareto={argument}");
        }
        // It needs the same libraries of Swift.
        if let Ok(object) = env::var("VIARETO_STORE_KIT") {
            println!("cargo::rerun-if-changed={object}");
            println!("cargo::rustc-link-arg-bin=viareto={object}");
            println!("cargo::rustc-link-arg-bin=viareto=-Wl,-framework,StoreKit");
        }
    }
}
