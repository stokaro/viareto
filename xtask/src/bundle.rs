//! The macOS application bundle. macOS hands links only to a bundle that
//! declares them, so a bare executable cannot be tried.
//!
//! `cargo xtask bundle` makes one for this machine, `cargo xtask package` one
//! for users.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Options, Result, cargo, extension, run, shortcuts, target_folder};

const INFO: &str = "apps/viareto/macos/Info.plist";
const ICON: &str = "apps/viareto/macos/Viareto.icns";
const SAFARI_INFO: &str = "apps/viareto/macos/Safari.plist";
const SHARE_INFO: &str = "apps/viareto/macos/Share.plist";
const SHORTCUTS_INFO: &str = "apps/viareto/macos/Shortcuts.plist";
/// What the extensions may do.
const RIGHTS: &str = "apps/viareto/macos/Extension.entitlements";
const SHORTCUTS_RIGHTS: &str = "apps/viareto/macos/Shortcuts.entitlements";
const SAFARI_PROGRAM: &str = "viareto-safari";
const SAFARI: &str = "Contents/PlugIns/ViaretoSafari.appex";
/// The program of the extension for the share menu, and the crate with it.
pub const SHARE_PROGRAM: &str = "viareto-share";
pub const SHARE_CRATE: &str = "viareto-platform-macos";
const SHARE: &str = "Contents/PlugIns/ViaretoShare.appex";
/// macOS looks for an extension of the newer kind in this folder.
const SHORTCUTS: &str = "Contents/Extensions/ViaretoShortcuts.appex";
/// The desktop program is the one that the bundle starts.
const PROGRAMS: [&str; 2] = ["viareto", "viareto-cli"];
/// The oldest macOS for the programs. The property lists say the same.
pub const OLDEST: &str = "12.0";

pub fn bundle(root: &Path, options: &Options) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("an application bundle can only be made on macOS".into());
    }
    cargo(
        root,
        options,
        &[
            "build",
            "-p",
            "viareto",
            "-p",
            "viareto-cli",
            "-p",
            SHARE_CRATE,
        ],
    )?;
    let target = target_folder(root);
    let mut built = target.clone();
    if let Some(triple) = &options.target {
        built.push(triple);
    }
    built.push(if options.release { "release" } else { "debug" });

    let bundle = target.join("bundle/Viareto.app");
    let architecture = match options.target.as_deref() {
        Some(triple) if triple.starts_with("x86_64") => "x86_64",
        Some(_) => "arm64",
        None if cfg!(target_arch = "x86_64") => "x86_64",
        None => "arm64",
    };
    assemble(root, &built, &[architecture], &bundle)?;
    sign(root, &bundle, &Signature::Local)?;
    println!("{}", bundle.display());
    Ok(())
}

/// Puts the application together, without a signature. `programs` is the
/// folder with the two programs and the one of the share menu.
pub fn assemble(root: &Path, programs: &Path, architectures: &[&str], bundle: &Path) -> Result<()> {
    if bundle.exists() {
        fs::remove_dir_all(bundle)?;
    }
    let contents = bundle.join("Contents");
    let inside: PathBuf = contents.join("MacOS");
    fs::create_dir_all(&inside)?;
    for program in PROGRAMS {
        fs::copy(programs.join(program), inside.join(program))?;
    }
    write_info(root, INFO, &contents)?;
    fs::create_dir_all(contents.join("Resources"))?;
    fs::copy(root.join(ICON), contents.join("Resources/Viareto.icns"))?;
    share(root, programs, &bundle.join(SHARE))?;
    let shortcuts = bundle.join(SHORTCUTS).join("Contents");
    shortcuts::build(root, architectures, &shortcuts)?;
    fs::copy(root.join(ICON), shortcuts.join("Resources/Viareto.icns"))?;
    write_info(root, SHORTCUTS_INFO, &shortcuts)?;
    safari(root, architectures, &bundle.join(SAFARI))
}

/// The extension for the share menu.
fn share(root: &Path, programs: &Path, bundle: &Path) -> Result<()> {
    let contents = bundle.join("Contents");
    for folder in ["MacOS", "Resources"] {
        fs::create_dir_all(contents.join(folder))?;
    }
    fs::copy(
        programs.join(SHARE_PROGRAM),
        contents.join("MacOS").join(SHARE_PROGRAM),
    )?;
    // The menu shows the icon of the extension, not the application's.
    fs::copy(root.join(ICON), contents.join("Resources/Viareto.icns"))?;
    write_info(root, SHARE_INFO, &contents)
}

/// The extension for Safari, which macOS finds inside the application.
fn safari(root: &Path, architectures: &[&str], bundle: &Path) -> Result<()> {
    let inside = bundle.join("Contents");
    let programs = inside.join("MacOS");
    fs::create_dir_all(&programs)?;
    write_info(root, SAFARI_INFO, &inside)?;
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
            .arg(format!("-mmacosx-version-min={OLDEST}"))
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

/// Signs from the inside to the outside.
pub fn sign(root: &Path, bundle: &Path, signature: &Signature) -> Result<()> {
    let [safari, share, shortcuts] =
        [SAFARI, SHARE, SHORTCUTS].map(|extension| bundle.join(extension));
    let [rights, of_shortcuts] = [RIGHTS, SHORTCUTS_RIGHTS].map(|file| root.join(file));
    let rights = rights.to_str().ok_or("the path is not UTF-8")?;
    let of_shortcuts = of_shortcuts.to_str().ok_or("the path is not UTF-8")?;
    let program = bundle.join("Contents/MacOS/viareto-cli");
    for (what, more) in [
        (safari.as_path(), &["--entitlements", rights][..]),
        (&share, &["--entitlements", rights]),
        (&shortcuts, &["--entitlements", of_shortcuts]),
        (&program, &[]),
        (bundle, &[]),
    ] {
        sign_one(root, what, more, signature)?;
    }
    Ok(())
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

fn write_info(root: &Path, info: &str, contents: &Path) -> Result<()> {
    let text = fs::read_to_string(root.join(info))?;
    let text = filled(&text, env!("CARGO_PKG_VERSION"))?;
    fs::write(contents.join("Info.plist"), text)?;
    Ok(())
}

/// Puts the version in. macOS takes numbers only, without a suffix.
fn filled(info: &str, version: &str) -> Result<String> {
    let number = version.split(['-', '+']).next().unwrap_or_default();
    let is_number = !number.is_empty()
        && number
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    if !is_number || !info.contains("<string>@VERSION@</string>") {
        return Err(format!("the version {version:?} does not fit into {INFO}").into());
    }
    Ok(info.replace(
        "<string>@VERSION@</string>",
        &format!("<string>{number}</string>"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_bundle_declares_links_and_pages() {
        let root = crate::workspace_root().unwrap();
        let info = fs::read_to_string(root.join(INFO)).unwrap();
        let info = filled(&info, "0.1.0-dev").unwrap();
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
                    SHARE_PROGRAM,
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
            let info = filled(&info, "0.1.0-dev").unwrap();
            assert!(says(&info, oldest));
            for value in values.into_iter().chain(["0.1.0"]) {
                assert!(
                    info.contains(&format!("<string>{value}</string>")),
                    "{value}"
                );
            }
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
    fn a_version_must_be_a_number() {
        let info = "<string>@VERSION@</string>";
        assert!(filled(info, "dev").is_err());
        assert!(filled(info, "1..2").is_err());
        assert!(filled("", "1.2.3").is_err());
    }
}
