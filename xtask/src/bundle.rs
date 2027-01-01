//! The macOS application bundle. macOS hands links only to a bundle that
//! declares them, so a bare executable cannot be tried.
//!
//! `cargo xtask bundle`, `cargo xtask sandbox` and `cargo xtask store-app` make
//! bundles for this Mac.
//! The universal disk image uses the standard bundle.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{
    Options, Result, cargo_command, cargo_with_options, extension, read, run, shortcuts, storekit,
    target_folder,
};

const INFO: &str = "apps/viareto/macos/Info.plist";
const ICON: &str = "apps/viareto/macos/Viareto.icns";
/// What the application collects: nothing.
const PRIVACY: &str = "apps/viareto/macos/PrivacyInfo.xcprivacy";
const SAFARI_INFO: &str = "apps/viareto/macos/Safari.plist";
const SHARE_INFO: &str = "apps/viareto/macos/Share.plist";
const SHORTCUTS_INFO: &str = "apps/viareto/macos/Shortcuts.plist";
const APP_RIGHTS: &str = "apps/viareto/macos/Sandbox.entitlements";
const HELPER_RIGHTS: &str = "apps/viareto/macos/Helper.entitlements";
/// What the extensions may do.
const RIGHTS: &str = "apps/viareto/macos/Extension.entitlements";
const SHORTCUTS_RIGHTS: &str = "apps/viareto/macos/Shortcuts.entitlements";
/// App Store Connect wants the program of an extension to have the name of the
/// folder.
const SAFARI_PROGRAM: &str = "ViaretoSafari";
const SAFARI: &str = "Contents/PlugIns/ViaretoSafari.appex";
/// What Cargo builds for the extension for the share menu, and the crate with it.
pub const SHARE_PROGRAM: &str = "viareto-share";
pub const SHARE_CRATE: &str = "viareto-platform-macos";
const SHARE: &str = "Contents/PlugIns/ViaretoShare.appex";
/// The name of that program in the bundle.
const SHARE_INSIDE: &str = "ViaretoShare";
/// macOS looks for an extension of the newer kind in this folder.
const SHORTCUTS: &str = "Contents/Extensions/ViaretoShortcuts.appex";
/// The desktop program is the one that the bundle starts.
pub const PROGRAMS: [&str; 2] = ["viareto", "viareto-cli"];
const SANDBOX_FEATURES: &str =
    "viareto-system/mac-app-sandbox,viareto-platform-macos/mac-app-sandbox";
/// Without the last one everything is free of charge.
const STORE_FEATURES: &str =
    "viareto-system/mac-app-sandbox,viareto-platform-macos/mac-app-sandbox,viareto/mac-app-store";
/// The ordinary development bundle and the disk image share this minimum.
pub const OLDEST: &str = "12.0";

/// Which programs to build and what they may do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Edition {
    Standard,
    /// The same application in the App Sandbox.
    Sandbox,
    /// The one that the App Store sells: the sandbox, a free mode and a purchase.
    Store,
}

impl Edition {
    /// The store application hosts App Intents, including its Focus filter.
    /// Its helper and both extensions target the same version as the app.
    fn minimum(self) -> &'static str {
        match self {
            Self::Standard => OLDEST,
            Self::Sandbox | Self::Store => shortcuts::OLDEST,
        }
    }
}

pub fn bundle(root: &Path, options: &Options, edition: Edition) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("an application bundle can only be made on macOS".into());
    }
    let target = target_folder(root);
    let mut args = vec![
        "build",
        "-p",
        "viareto",
        "-p",
        "viareto-cli",
        "-p",
        SHARE_CRATE,
    ];
    // Build the app and its helper together with the same system services.
    // Leave the ordinary executables in target/debug or target/release alone.
    let separate = target.join("sandbox-build");
    let mut built = match edition {
        Edition::Standard => target.clone(),
        Edition::Sandbox | Edition::Store => {
            args.extend([
                "-p",
                "viareto-system",
                "--features",
                if edition == Edition::Store {
                    STORE_FEATURES
                } else {
                    SANDBOX_FEATURES
                },
                "--target-dir",
                separate.to_str().ok_or("the path is not UTF-8")?,
            ]);
            separate.clone()
        }
    };
    let architecture = match options.target.as_deref() {
        Some(triple) if triple.starts_with("x86_64") => "x86_64",
        Some(_) => "arm64",
        None if cfg!(target_arch = "x86_64") => "x86_64",
        None => "arm64",
    };
    let mut cargo = cargo_with_options(options, &args)?;
    cargo.env("MACOSX_DEPLOYMENT_TARGET", edition.minimum());
    cargo
        .env_remove("VIARETO_APP_INTENTS")
        .env_remove("VIARETO_SWIFT_RUNTIME")
        .env_remove("VIARETO_STORE_KIT");
    let actions = if edition == Edition::Standard {
        None
    } else {
        Some(shortcuts::hosted(root, architecture, &mut cargo)?)
    };
    if edition == Edition::Store {
        storekit::adapter(root, architecture, &mut cargo)?;
    }
    run(root, &mut cargo)?;
    if let Some(triple) = &options.target {
        built.push(triple);
    }
    built.push(if options.release { "release" } else { "debug" });

    let bundle = target.join(match edition {
        Edition::Standard => "bundle/Viareto.app",
        Edition::Sandbox => "sandbox/Viareto.app",
        Edition::Store => "store/Viareto.app",
    });
    assemble(root, &built, &[architecture], &bundle, edition)?;
    if let Some(resources) = actions {
        add_actions(root, &resources, &bundle)?;
    }
    verify_targets(&bundle, edition)?;
    match edition {
        Edition::Standard => sign(root, &bundle, &Signature::Local, edition)?,
        Edition::Sandbox | Edition::Store => {
            sign(root, &bundle, &Signature::Limited, edition)?;
            run(
                root,
                Command::new("/bin/bash")
                    .arg("xtask/src/verify-sandbox.sh")
                    .arg(&bundle),
            )?;
        }
    }
    println!("{}", bundle.display());
    Ok(())
}

/// The description of the actions that the application hosts.
pub fn add_actions(root: &Path, resources: &Path, bundle: &Path) -> Result<()> {
    run(
        root,
        Command::new("/usr/bin/ditto")
            .arg(resources)
            .arg(bundle.join("Contents/Resources")),
    )
}

/// Builds the programs of one architecture for the store. Returns the folder
/// with them and the one with the description of the actions.
pub fn sold(root: &Path, target: &str, architecture: &str) -> Result<(PathBuf, PathBuf)> {
    let folder = target_folder(root).join("sandbox-build");
    let mut cargo = cargo_command();
    cargo
        .args(["build", "--locked", "--release", "--target", target])
        .args(["-p", "viareto", "-p", "viareto-cli", "-p", SHARE_CRATE])
        .args(["-p", "viareto-system", "--features", STORE_FEATURES])
        .arg("--target-dir")
        .arg(&folder)
        .env("MACOSX_DEPLOYMENT_TARGET", Edition::Store.minimum());
    let actions = shortcuts::hosted(root, architecture, &mut cargo)?;
    storekit::adapter(root, architecture, &mut cargo)?;
    run(root, &mut cargo)?;
    Ok((folder.join(target).join("release"), actions))
}

/// Puts the application together, without a signature. `programs` is the
/// folder with the two programs and the one of the share menu.
pub fn assemble(
    root: &Path,
    programs: &Path,
    architectures: &[&str],
    bundle: &Path,
    edition: Edition,
) -> Result<()> {
    if bundle.exists() {
        fs::remove_dir_all(bundle)?;
    }
    let contents = bundle.join("Contents");
    let inside: PathBuf = contents.join("MacOS");
    fs::create_dir_all(&inside)?;
    for program in PROGRAMS {
        fs::copy(programs.join(program), inside.join(program))?;
    }
    let minimum = edition.minimum();
    write_info(root, INFO, &contents, minimum)?;
    fs::create_dir_all(contents.join("Resources"))?;
    fs::copy(root.join(ICON), contents.join("Resources/Viareto.icns"))?;
    fs::copy(
        root.join(PRIVACY),
        contents.join("Resources/PrivacyInfo.xcprivacy"),
    )?;
    crate::texts::apple::services(root, &contents)?;
    share(root, programs, &bundle.join(SHARE), minimum)?;
    // The sandboxed build links the actions into the application instead.
    if edition == Edition::Standard {
        let shortcuts = bundle.join(SHORTCUTS).join("Contents");
        shortcuts::build(root, architectures, &shortcuts)?;
        fs::copy(root.join(ICON), shortcuts.join("Resources/Viareto.icns"))?;
        write_info(root, SHORTCUTS_INFO, &shortcuts, shortcuts::OLDEST)?;
    }
    safari(root, architectures, &bundle.join(SAFARI), minimum)
}

/// Check the single-architecture development bundles before signing them.
/// The disk image has its own check of both slices in verify-macos.sh.
fn verify_targets(bundle: &Path, edition: Edition) -> Result<()> {
    let minimum = edition.minimum();
    for program in PROGRAMS {
        verify_minimum(&bundle.join("Contents/MacOS").join(program), minimum)?;
    }
    for (folder, program, oldest) in [
        (SHARE, SHARE_INSIDE, minimum),
        (SAFARI, SAFARI_PROGRAM, minimum),
        (SHORTCUTS, shortcuts::PROGRAM, shortcuts::OLDEST),
    ] {
        if folder == SHORTCUTS && edition != Edition::Standard {
            continue;
        }
        let file = bundle.join(folder).join("Contents/MacOS").join(program);
        verify_minimum(&file, oldest)?;
    }
    Ok(())
}

fn verify_minimum(program: &Path, expected: &str) -> Result<()> {
    let info = read(
        Command::new("xcrun")
            .args(["vtool", "-show-build"])
            .arg(program),
    )?;
    let found = deployment_target(&info);
    if found != Some(expected) {
        return Err(format!(
            "{}: expected macOS {expected}, found {found:?}",
            program.display()
        )
        .into());
    }
    Ok(())
}

fn deployment_target(info: &str) -> Option<&str> {
    info.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        if fields.next()? == "minos" {
            return fields.next();
        }
        None
    })
}

/// The extension for the share menu.
fn share(root: &Path, programs: &Path, bundle: &Path, minimum: &str) -> Result<()> {
    let contents = bundle.join("Contents");
    for folder in ["MacOS", "Resources"] {
        fs::create_dir_all(contents.join(folder))?;
    }
    fs::copy(
        programs.join(SHARE_PROGRAM),
        contents.join("MacOS").join(SHARE_INSIDE),
    )?;
    // The menu shows the icon of the extension, not the application's.
    fs::copy(root.join(ICON), contents.join("Resources/Viareto.icns"))?;
    write_info(root, SHARE_INFO, &contents, minimum)
}

/// The extension for Safari, which macOS finds inside the application.
fn safari(root: &Path, architectures: &[&str], bundle: &Path, minimum: &str) -> Result<()> {
    let inside = bundle.join("Contents");
    let programs = inside.join("MacOS");
    fs::create_dir_all(&programs)?;
    write_info(root, SAFARI_INFO, &inside, minimum)?;
    extension::safari(root, &inside.join("Resources"))?;
    // macOS wants a program that starts in a function of the system. The
    // extension has nothing for it to do, so it has no code of its own.
    let mut compiler = Command::new("/usr/bin/cc");
    for architecture in architectures {
        compiler.args(["-arch", architecture]);
    }
    run(
        root,
        compiler
            .arg(format!("-mmacosx-version-min={minimum}"))
            .args(["-fapplication-extension", "-framework", "Foundation"])
            .args(["-Wl,-e,_NSExtensionMain", "-x", "c", "/dev/null", "-o"])
            .arg(programs.join(SAFARI_PROGRAM)),
    )
}

/// Who signs.
pub enum Signature {
    /// Nobody. The system of this machine accepts it, and a debugger can look
    /// into the program.
    Local,
    /// Nobody, and with the limits that a program for users has.
    Limited,
    /// An identity of the keychain, with the time from Apple.
    Identity(String),
}

/// The files with what each program of the sandboxed application may do.
pub struct Rights {
    app: PathBuf,
    helper: PathBuf,
    safari: PathBuf,
    share: PathBuf,
}

impl Rights {
    pub fn sandbox(root: &Path) -> Rights {
        Rights {
            app: root.join(APP_RIGHTS),
            helper: root.join(HELPER_RIGHTS),
            safari: root.join(RIGHTS),
            share: root.join(RIGHTS),
        }
    }

    /// Where the application and its extensions are in the bundle.
    pub fn parts(&self) -> [&'static str; 3] {
        ["", SAFARI, SHARE]
    }

    /// The same with their identifiers and rights. Each needs a provisioning
    /// profile of its own. The helper has the sandbox of the application and
    /// takes no other right.
    pub fn with_profiles(&mut self) -> [(&'static str, &'static str, &mut PathBuf); 3] {
        [
            ("", "com.stokaro.viareto", &mut self.app),
            (SAFARI, "com.stokaro.viareto.safari", &mut self.safari),
            (SHARE, "com.stokaro.viareto.share", &mut self.share),
        ]
    }
}

/// Signs the sandboxed application from the inside to the outside.
pub fn sign_with(root: &Path, bundle: &Path, signature: &Signature, rights: &Rights) -> Result<()> {
    for (what, rights) in [
        (bundle.join(SAFARI), &rights.safari),
        (bundle.join(SHARE), &rights.share),
        (bundle.join("Contents/MacOS/viareto-cli"), &rights.helper),
        (bundle.to_path_buf(), &rights.app),
    ] {
        let rights = rights.to_str().ok_or("the path is not UTF-8")?;
        sign_one(root, &what, &["--entitlements", rights], signature)?;
    }
    Ok(())
}

/// Signs from the inside to the outside.
pub fn sign(root: &Path, bundle: &Path, signature: &Signature, edition: Edition) -> Result<()> {
    if edition != Edition::Standard {
        return sign_with(root, bundle, signature, &Rights::sandbox(root));
    }
    let with_rights =
        |what: &Path, rights: &str| sign_one(root, what, &["--entitlements", rights], signature);
    for extension in [SAFARI, SHARE] {
        with_rights(&bundle.join(extension), RIGHTS)?;
    }
    let program = bundle.join("Contents/MacOS/viareto-cli");
    with_rights(&bundle.join(SHORTCUTS), SHORTCUTS_RIGHTS)?;
    sign_one(root, &program, &[], signature)?;
    sign_one(root, bundle, &[], signature)
}

pub fn sign_one(root: &Path, what: &Path, more: &[&str], signature: &Signature) -> Result<()> {
    let mut command = Command::new("/usr/bin/codesign");
    command.arg("--force").args(more);
    match signature {
        Signature::Local => command.args(["--sign", "-"]),
        Signature::Limited => command.args(["--sign", "-", "--options", "runtime"]),
        Signature::Identity(identity) => {
            command.args(["--sign", identity, "--options", "runtime", "--timestamp"])
        }
    };
    run(root, command.arg(what))
}

fn write_info(root: &Path, info: &str, contents: &Path, minimum: &str) -> Result<()> {
    let text = fs::read_to_string(root.join(info))?;
    let text = filled(&text, env!("CARGO_PKG_VERSION"), minimum)?;
    fs::write(contents.join("Info.plist"), text)?;
    Ok(())
}

/// Puts the version in. macOS takes numbers only, without a suffix.
fn filled(info: &str, version: &str, minimum: &str) -> Result<String> {
    let number = version.split(['-', '+']).next().unwrap_or_default();
    let is_number = !number.is_empty()
        && number
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    if !is_number || !info.contains("<string>@VERSION@</string>") {
        return Err(format!("the version {version:?} does not fit into {INFO}").into());
    }
    if info.matches("<string>@MINIMUM@</string>").count() != 1 {
        return Err("expected one deployment target in the property list".into());
    }
    Ok(info
        .replace("@VERSION@", number)
        .replace("@MINIMUM@", minimum))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_minimum_comes_from_the_binary_instead_of_the_sdk() {
        let info = "cmd LC_BUILD_VERSION\n platform MACOS\n minos 12.0\n   sdk 27.2\n";
        assert_eq!(deployment_target(info), Some(OLDEST));
        assert_eq!(deployment_target("sdk 12.0\n"), None);
        assert_ne!(deployment_target(" minos 11.0\n sdk 12.0\n"), Some(OLDEST));
    }

    fn says_oldest(info: &str) -> bool {
        says(info, OLDEST)
    }

    fn says(info: &str, oldest: &str) -> bool {
        let after = info.split("<key>LSMinimumSystemVersion</key>").nth(1);
        after.is_some_and(|rest| {
            rest.trim_start()
                .starts_with(&format!("<string>{oldest}</string>"))
        })
    }

    #[test]
    fn only_the_store_app_uses_the_minimum_of_its_hosted_actions_everywhere() {
        let root = crate::workspace_root().unwrap();
        for (edition, expected) in [(Edition::Standard, "12.0"), (Edition::Sandbox, "13.0")] {
            assert_eq!(edition.minimum(), expected);
            for name in [INFO, SAFARI_INFO, SHARE_INFO] {
                let template = fs::read_to_string(root.join(name)).unwrap();
                let info = filled(&template, "1.0.0", edition.minimum()).unwrap();
                assert!(says(&info, expected), "{name}");
                assert!(!info.contains("@MINIMUM@"));
                assert!(filled(&info, "2", expected).is_err());
                let fixed = template.replace("@MINIMUM@", "12.0");
                assert!(filled(&fixed, "1.0.0", expected).is_err());
                assert!(filled(&template.repeat(2), "1.0.0", expected).is_err());
            }
        }
    }

    #[test]
    fn the_bundle_declares_links_and_pages() {
        let root = crate::workspace_root().unwrap();
        let info = fs::read_to_string(root.join(INFO)).unwrap();
        let info = filled(&info, "0.1.0-dev", OLDEST).unwrap();
        assert_eq!(info.matches("<string>0.1.0</string>").count(), 2);
        assert!(says_oldest(&info));
        for value in [
            "com.stokaro.viareto",
            "http",
            "https",
            "public.html",
            "viareto",
        ] {
            assert!(
                info.contains(&format!("<string>{value}</string>")),
                "{value}"
            );
        }
        // The name of the program is the same word as the scheme.
        let schemes = info.split("<key>CFBundleURLSchemes</key>").skip(1);
        let lists = schemes.filter_map(|rest| rest.split("</array>").next());
        assert!(
            lists
                .into_iter()
                .any(|list| list.contains("<string>viareto</string>"))
        );
    }

    #[test]
    fn the_extensions_belong_to_the_application() {
        let root = crate::workspace_root().unwrap();
        // macOS takes only an identifier that begins with the application's.
        for (info, oldest, values) in [
            (
                SAFARI_INFO,
                OLDEST,
                [
                    "com.stokaro.viareto.safari",
                    "com.apple.Safari.web-extension",
                    SAFARI_PROGRAM,
                ],
            ),
            (
                SHARE_INFO,
                OLDEST,
                [
                    "com.stokaro.viareto.share",
                    "com.apple.share-services",
                    SHARE_INSIDE,
                ],
            ),
            (
                SHORTCUTS_INFO,
                shortcuts::OLDEST,
                [
                    "com.stokaro.viareto.shortcuts",
                    "com.apple.appintents-extension",
                    shortcuts::PROGRAM,
                ],
            ),
        ] {
            let info = fs::read_to_string(root.join(info)).unwrap();
            let info = filled(&info, "0.1.0-dev", oldest).unwrap();
            assert!(says(&info, oldest));
            for value in values.into_iter().chain(["0.1.0"]) {
                assert!(
                    info.contains(&format!("<string>{value}</string>")),
                    "{value}"
                );
            }
        }
        // App Store Connect refuses an extension whose program has another name
        // than its folder.
        for (info, folder) in [
            (SAFARI_INFO, SAFARI),
            (SHARE_INFO, SHARE),
            (SHORTCUTS_INFO, SHORTCUTS),
        ] {
            let info = fs::read_to_string(root.join(info)).unwrap();
            let (_, after) = info.split_once("<key>CFBundleExecutable</key>").unwrap();
            let named = after.split(['<', '>']).nth(2).unwrap();
            let stem = Path::new(folder).file_stem().unwrap();
            assert_eq!(stem, named, "{folder}");
        }
        // The shell compares the folder with the one of a sender.
        let shell = root.join("crates/platform-macos/src");
        let code = fs::read_to_string(shell.join("share.rs")).unwrap();
        assert!(code.contains(&format!("\"{SHARE}\"")));
        // macOS makes an object of the class that the property list names.
        let class = fs::read_to_string(shell.join("native/share.rs")).unwrap();
        let info = fs::read_to_string(root.join(SHARE_INFO)).unwrap();
        assert!(class.contains("#[name = \"ViaretoShare\"]"));
        assert!(info.contains("<string>ViaretoShare</string>"));
        for rights in [RIGHTS, SHORTCUTS_RIGHTS] {
            let rights = fs::read_to_string(root.join(rights)).unwrap();
            assert!(rights.contains("com.apple.security.app-sandbox"));
        }
    }

    #[test]
    fn only_the_sandboxed_application_keeps_folder_grants() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let scoped = "com.apple.security.files.bookmarks.app-scope";
        for rights in [APP_RIGHTS, HELPER_RIGHTS, RIGHTS, SHORTCUTS_RIGHTS] {
            let text = fs::read_to_string(root.join(rights)).unwrap();
            assert_eq!(text.contains(scoped), rights == APP_RIGHTS, "{rights}");
        }
    }

    #[test]
    fn what_the_store_sells_is_the_sandboxed_application_with_a_purchase() {
        let more = STORE_FEATURES.strip_prefix(SANDBOX_FEATURES).unwrap();
        assert_eq!(more, ",viareto/mac-app-store");
        // The names of the class and of its products are the same everywhere.
        let root = crate::workspace_root().unwrap();
        let read = |file: &str| fs::read_to_string(root.join(file)).unwrap();
        let adapter = read("crates/platform-macos/store/Store.swift");
        assert!(adapter.contains("@objc(ViaretoStore)"));
        let shell = read("crates/platform-macos/src/native/store.rs");
        assert!(shell.contains("c\"ViaretoStore\""));
        for product in ["com.stokaro.viareto.full", "com.stokaro.viareto.trial"] {
            for file in [
                "crates/platform-macos/store/Store.swift",
                "xtask/src/check-store/Local.storekit",
                "docs/development.md",
            ] {
                assert!(read(file).contains(product), "{product} in {file}");
            }
        }
    }

    #[test]
    fn a_version_must_be_a_number() {
        let info = "<string>@VERSION@</string><string>@MINIMUM@</string>";
        assert!(filled(info, "dev", OLDEST).is_err());
        assert!(filled(info, "1..2", OLDEST).is_err());
        assert!(filled("<string>@MINIMUM@</string>", "1.2.3", OLDEST).is_err());
    }
}
