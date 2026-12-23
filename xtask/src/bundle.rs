//! The macOS application bundle for development. macOS hands links only to a
//! bundle that declares them, so a bare executable cannot be tried.
//!
//! It is signed for this machine only. Packages for users are
//! <https://github.com/stokaro/viareto/issues/40>.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Options, Result, cargo, extension, run};

const INFO: &str = "apps/viareto/macos/Info.plist";
const SAFARI_INFO: &str = "apps/viareto/macos/Safari.plist";
const SAFARI_RIGHTS: &str = "apps/viareto/macos/Safari.entitlements";
const SAFARI_PROGRAM: &str = "viareto-safari";
/// The desktop program is the one that the bundle starts.
const PROGRAMS: [&str; 2] = ["viareto", "viareto-cli"];

pub fn bundle(root: &Path, options: &Options) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("an application bundle can only be made on macOS".into());
    }
    cargo(
        root,
        options,
        &["build", "-p", "viareto", "-p", "viareto-cli"],
    )?;
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |folder| root.join(folder));
    let mut built = target.clone();
    if let Some(triple) = &options.target {
        built.push(triple);
    }
    built.push(if options.release { "release" } else { "debug" });

    let bundle = target.join("bundle/Viareto.app");
    let contents = bundle.join("Contents");
    if bundle.exists() {
        fs::remove_dir_all(&bundle)?;
    }
    let programs: PathBuf = contents.join("MacOS");
    fs::create_dir_all(&programs)?;
    for program in PROGRAMS {
        fs::copy(built.join(program), programs.join(program))?;
    }
    write_info(root, INFO, &contents)?;
    safari(root, options, &contents)?;
    sign(root, &programs.join("viareto-cli"), &[])?;
    sign(root, &bundle, &[])?;
    println!("{}", bundle.display());
    Ok(())
}

/// The extension for Safari, which macOS finds inside the application.
fn safari(root: &Path, options: &Options, contents: &Path) -> Result<()> {
    let bundle = contents.join("PlugIns/ViaretoSafari.appex");
    let inside = bundle.join("Contents");
    let programs = inside.join("MacOS");
    fs::create_dir_all(&programs)?;
    write_info(root, SAFARI_INFO, &inside)?;
    extension::safari(root, &inside.join("Resources"))?;
    // macOS wants a program that starts in a function of the system. The
    // extension has nothing for it to do, so it has no code of its own.
    let architecture = match options.target.as_deref() {
        Some(triple) if triple.starts_with("x86_64") => "x86_64",
        Some(_) => "arm64",
        None if cfg!(target_arch = "x86_64") => "x86_64",
        None => "arm64",
    };
    run(
        root,
        Command::new("/usr/bin/cc")
            .args(["-arch", architecture, "-mmacosx-version-min=12.0"])
            .args(["-fapplication-extension", "-framework", "Foundation"])
            .args(["-Wl,-e,_NSExtensionMain", "-x", "c", "/dev/null", "-o"])
            .arg(programs.join(SAFARI_PROGRAM)),
    )?;
    sign(root, &bundle, &["--entitlements", SAFARI_RIGHTS])
}

fn write_info(root: &Path, info: &str, contents: &Path) -> Result<()> {
    let text = fs::read_to_string(root.join(info))?;
    let text = filled(&text, env!("CARGO_PKG_VERSION"))?;
    fs::write(contents.join("Info.plist"), text)?;
    Ok(())
}

fn sign(root: &Path, what: &Path, more: &[&str]) -> Result<()> {
    run(
        root,
        Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .args(more)
            .arg(what),
    )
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

    #[test]
    fn the_bundle_declares_links_and_pages() {
        let root = crate::workspace_root().unwrap();
        let info = fs::read_to_string(root.join(INFO)).unwrap();
        let info = filled(&info, "0.1.0-dev").unwrap();
        assert_eq!(info.matches("<string>0.1.0</string>").count(), 2);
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
    fn the_extension_belongs_to_the_application() {
        let root = crate::workspace_root().unwrap();
        let info = fs::read_to_string(root.join(SAFARI_INFO)).unwrap();
        let info = filled(&info, "0.1.0-dev").unwrap();
        // macOS takes only an identifier that begins with the application's.
        for value in [
            "0.1.0",
            "com.stokaro.viareto.safari",
            "com.apple.Safari.web-extension",
            SAFARI_PROGRAM,
        ] {
            assert!(
                info.contains(&format!("<string>{value}</string>")),
                "{value}"
            );
        }
        let rights = fs::read_to_string(root.join(SAFARI_RIGHTS)).unwrap();
        assert!(rights.contains("com.apple.security.app-sandbox"));
    }

    #[test]
    fn a_version_must_be_a_number() {
        let info = "<string>@VERSION@</string>";
        assert!(filled(info, "dev").is_err());
        assert!(filled(info, "1..2").is_err());
        assert!(filled("", "1.2.3").is_err());
    }
}
