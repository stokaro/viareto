//! The disk image for macOS, with one application for both architectures.
//!
//! Without credentials the application has no signature of a developer, and
//! the name of the image says so. macOS then asks the user to allow it in
//! System Settings. With `VIARETO_SIGN_IDENTITY` it is signed, and with the
//! three variables of [`Notary`] Apple checks it as well.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use super::{Build, notices, programs, put};
use crate::bundle::{
    Edition, OLDEST, SHARE_CRATE, SHARE_PROGRAM, Signature, assemble, sign, sign_one,
};
use crate::{Result, cargo_command, run};

pub const TARGET: &str = "universal-apple-darwin";
pub(super) const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
pub(super) const ARCHITECTURES: [&str; 2] = ["arm64", "x86_64"];

/// A key for the App Store Connect API, which `notarytool` takes.
struct Notary {
    /// `VIARETO_NOTARY_KEY`, the file with the key.
    key: String,
    /// `VIARETO_NOTARY_KEY_ID`
    id: String,
    /// `VIARETO_NOTARY_ISSUER`
    issuer: String,
}

/// What the environment has for the signature.
struct Credentials {
    identity: Option<String>,
    notary: Option<Notary>,
}

impl Credentials {
    fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Credentials> {
        let variable = |name: &str| variable(name).filter(|value| !value.is_empty());
        let identity = variable("VIARETO_SIGN_IDENTITY");
        let names = [
            "VIARETO_NOTARY_KEY",
            "VIARETO_NOTARY_KEY_ID",
            "VIARETO_NOTARY_ISSUER",
        ];
        let notary = match names.map(variable) {
            [Some(key), Some(id), Some(issuer)] => Some(Notary { key, id, issuer }),
            [None, None, None] => None,
            _ => return Err(format!("{} belong together", names.join(", ")).into()),
        };
        if notary.is_some() && identity.is_none() {
            return Err("Apple checks only what VIARETO_SIGN_IDENTITY has signed".into());
        }
        Ok(Credentials { identity, notary })
    }
}

impl Notary {
    /// Lets Apple check a file, and puts the answer on `what`, so that the
    /// first start needs no network.
    fn check(&self, root: &Path, file: &Path, what: &Path) -> Result<()> {
        run(
            root,
            Command::new("xcrun")
                .args(["notarytool", "submit"])
                .arg(file)
                .args(["--key", &self.key, "--key-id", &self.id])
                .args(["--issuer", &self.issuer, "--wait", "--timeout", "30m"]),
        )?;
        run(
            root,
            Command::new("xcrun").args(["stapler", "staple"]).arg(what),
        )
    }
}

pub fn packages(root: &Path, build: &Build, folder: &Path) -> Result<Vec<PathBuf>> {
    let credentials = Credentials::read(|name| std::env::var(name).ok())?;
    let work = folder.join("work");
    let both = work.join("programs");
    fs::create_dir_all(&both)?;
    let mut built = Vec::new();
    for target in TARGETS {
        built.push(programs(
            root,
            target,
            &[("MACOSX_DEPLOYMENT_TARGET", OLDEST)],
        )?);
        // On its own, because it needs less of the shell than the
        // application.
        let mut share = cargo_command();
        share
            .args(["build", "--locked", "--release", "--target", target])
            .args(["-p", SHARE_CRATE, "--bin", SHARE_PROGRAM])
            .env("MACOSX_DEPLOYMENT_TARGET", OLDEST);
        run(root, &mut share)?;
    }
    for program in super::PROGRAMS.into_iter().chain([SHARE_PROGRAM]) {
        let to = both.join(program);
        let mut join = Command::new("/usr/bin/lipo");
        join.arg("-create");
        join.args(built.iter().map(|folder| folder.join(program)));
        run(root, join.arg("-output").arg(&to))?;
        run(root, Command::new("/usr/bin/strip").arg("-x").arg(&to))?;
    }

    let image = work.join("image");
    let bundle = image.join("Viareto.app");
    assemble(root, &both, &ARCHITECTURES, &bundle, Edition::Standard)?;
    let about = bundle.join("Contents/Resources/About");
    notices(root, &about, belongs)?;
    put(
        &about.join("BUILD-INFO.json"),
        build.info()?.as_bytes(),
        false,
    )?;
    let signature = match &credentials.identity {
        Some(identity) => Signature::Identity(identity.clone()),
        None => Signature::Limited,
    };
    sign(root, &bundle, &signature, Edition::Standard)?;
    if let Some(notary) = &credentials.notary {
        let archive = work.join("Viareto.zip");
        run(
            root,
            Command::new("/usr/bin/ditto")
                .args(["-c", "-k", "--keepParent"])
                .arg(&bundle)
                .arg(&archive),
        )?;
        notary.check(root, &archive, &bundle)?;
    }

    // The user drags the application onto this.
    run(
        root,
        Command::new("ln")
            .args(["-s", "/Applications"])
            .arg(image.join("Applications")),
    )?;
    let package = folder.join(name(&build.file_version(), &credentials));
    create(root, &image, &package)?;
    if credentials.identity.is_some() {
        sign_one(root, &package, &[], &signature)?;
    }
    if let Some(notary) = &credentials.notary {
        notary.check(root, &package, &package)?;
    }
    fs::remove_dir_all(&work)?;
    Ok(vec![package])
}

/// The name of the image says what macOS thinks of it.
fn name(version: &str, credentials: &Credentials) -> String {
    let what = match credentials {
        Credentials { identity: None, .. } => "-unsigned",
        Credentials { notary: None, .. } => "-not-notarized",
        _ => "",
    };
    format!("Viareto-{version}{what}.dmg")
}

/// `hdiutil` fails now and then with "Resource busy", when another program
/// looks at the new volume.
fn create(root: &Path, from: &Path, to: &Path) -> Result<()> {
    let mut left = 5;
    loop {
        let result = run(
            root,
            Command::new("/usr/bin/hdiutil")
                .args(["create", "-quiet", "-ov", "-volname", "Viareto"])
                .args(["-fs", "HFS+", "-format", "ULMO", "-srcfolder"])
                .arg(from)
                .arg(to),
        );
        left -= 1;
        if result.is_ok() || left == 0 {
            return result;
        }
        sleep(Duration::from_secs(5));
    }
}

/// The application has code under both licenses of Viareto.
pub(super) fn belongs(name: &str) -> bool {
    name == "dependencies.md" || name.ends_with(".txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(variables: &[(&str, &str)]) -> Result<Credentials> {
        Credentials::read(|name| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_name_says_who_signed() {
        let key = [
            ("VIARETO_NOTARY_KEY", "a.p8"),
            ("VIARETO_NOTARY_KEY_ID", "id"),
            ("VIARETO_NOTARY_ISSUER", "issuer"),
        ];
        let identity = ("VIARETO_SIGN_IDENTITY", "Developer ID Application: A");
        let name = |variables: &[_]| name("1.2.3", &read(variables).unwrap());
        assert_eq!(name(&[]), "Viareto-1.2.3-unsigned.dmg");
        // A secret that CI does not have is an empty variable.
        assert_eq!(
            name(&[("VIARETO_SIGN_IDENTITY", "")]),
            "Viareto-1.2.3-unsigned.dmg"
        );
        assert_eq!(name(&[identity]), "Viareto-1.2.3-not-notarized.dmg");
        assert_eq!(
            name(&[identity, key[0], key[1], key[2]]),
            "Viareto-1.2.3.dmg"
        );
        assert!(read(&key).is_err());
        assert!(read(&[identity, key[0]]).is_err());
    }

    #[test]
    fn the_application_has_both_licenses() {
        assert!(belongs("PolyForm-Strict-1.0.0.txt"));
        assert!(belongs("dependencies.md"));
        assert!(!belongs("README.md"));
        assert!(!belongs("upstream.json"));
    }
}
