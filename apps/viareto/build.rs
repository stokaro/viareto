//! Links the Plasma shell's QML and gives the program on Windows its icon,
//! description and manifest.
//! WinUI finds its classes in the manifest, and the messages of Windows their
//! present look.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A Mac bundle can follow a plain build in the same target directory.
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    // Tests use all features with neither adapter. Only the packaging commands
    // link a purchase implementation into the desktop executable.
    println!("cargo::rustc-check-cfg=cfg(sells)");
    println!("cargo::rustc-check-cfg=cfg(paddle)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        link_swift();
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

/// App Intents live in the sandbox host or in a separate extension. Direct
/// downloads only need the Swift runtime for offline key verification.
fn link_swift() {
    for name in [
        "VIARETO_APP_INTENTS",
        "VIARETO_SWIFT_RUNTIME",
        "VIARETO_STORE_KIT",
        "VIARETO_PADDLE_ADAPTER",
        "VIARETO_CHECKOUT_URL",
        "VIARETO_SPARKLE",
    ] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    let actions = env::var("VIARETO_APP_INTENTS").ok();
    let store = env::var("VIARETO_STORE_KIT").ok();
    let direct = env::var("VIARETO_PADDLE_ADAPTER").ok();
    let apple = cfg!(feature = "mac-app-store");
    let paddle = cfg!(feature = "paddle");
    if direct.is_some() {
        assert!(
            paddle && !apple && actions.is_none() && store.is_none(),
            "a Paddle build cannot include the sandbox host or StoreKit"
        );
        let url = env::var("VIARETO_CHECKOUT_URL").expect("public checkout URL");
        assert!(url.starts_with("https://") && !url.contains(char::is_whitespace));
        println!("cargo::rustc-env=VIARETO_CHECKOUT_URL={url}");
        println!("cargo::rustc-cfg=paddle");
        println!("cargo::rustc-cfg=sells");
        // The updater, which only this edition has in its bundle.
        let sparkle = env::var("VIARETO_SPARKLE").expect("the framework of Sparkle");
        println!("cargo::rustc-link-arg-bin=viareto=-F{sparkle}");
        println!("cargo::rustc-link-arg-bin=viareto=-Wl,-framework,Sparkle");
        println!("cargo::rustc-link-arg-bin=viareto=-Wl,-rpath,@executable_path/../Frameworks");
    } else if store.is_some() {
        assert!(apple && !paddle, "StoreKit requires only mac-app-store");
        println!("cargo::rustc-cfg=sells");
    } else if paddle && !apple {
        panic!("use cargo xtask paddle-package to supply the license adapter");
    }
    if actions.is_some() || direct.is_some() {
        let runtime = env::var("VIARETO_SWIFT_RUNTIME").expect("Swift libraries");
        println!("cargo::rustc-link-arg-bin=viareto=-L{runtime}");
        println!("cargo::rustc-link-arg-bin=viareto=-L/usr/lib/swift");
    }
    for (object, framework) in [
        (actions, "AppIntents"),
        (store, "StoreKit"),
        (direct, "CryptoKit"),
    ] {
        if let Some(object) = object {
            println!("cargo::rerun-if-changed={object}");
            println!("cargo::rustc-link-arg-bin=viareto={object}");
            println!("cargo::rustc-link-arg-bin=viareto=-Wl,-framework,{framework}");
        }
    }
}
