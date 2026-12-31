//! The installer package for the Mac App Store.
//!
//! It has the sandboxed application with the purchase, for both architectures. The command uploads
//! nothing and registers nothing. Without credentials nobody has signed the
//! package, and its name says so. These variables belong to it:
//!
//! - `VIARETO_STORE_IDENTITY`: the certificate "Apple Distribution".
//! - `VIARETO_STORE_INSTALLER`: the certificate for the installer package.
//! - `VIARETO_STORE_PROFILES`: a folder with a provisioning profile for the
//!   application and each extension, `IDENTIFIER.provisionprofile`. TestFlight
//!   takes no build without them.
//! - `VIARETO_BUILD_NUMBER`: tells two uploads of one version apart. Otherwise it
//!   is the number of commits.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::macos::{ARCHITECTURES, TARGETS, belongs};
use super::{Build, folder, hash, name_of, notices, put};
use crate::bundle::{self, Edition, Rights, Signature};
use crate::{Result, git, read, run};

const TARGET: &str = "mac-app-store";

struct Credentials {
    identity: String,
    installer: String,
    profiles: Option<PathBuf>,
}

impl Credentials {
    fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Option<Credentials>> {
        let variable = |name: &str| variable(name).filter(|value| !value.is_empty());
        let names = ["VIARETO_STORE_IDENTITY", "VIARETO_STORE_INSTALLER"];
        let profiles = variable("VIARETO_STORE_PROFILES").map(PathBuf::from);
        match names.map(variable) {
            [Some(identity), Some(installer)] => Ok(Some(Credentials {
                identity,
                installer,
                profiles,
            })),
            [None, None] if profiles.is_none() => Ok(None),
            _ => Err(format!("{} belong together", names.join(" and ")).into()),
        }
    }
}

/// One to three numbers, as macOS wants them.
fn build_number(given: Option<String>, commits: &str) -> Result<String> {
    let number = given
        .filter(|number| !number.is_empty())
        .unwrap_or_else(|| commits.to_owned());
    let parts: Vec<&str> = number.split('.').collect();
    let is_number = |part: &&str| {
        !part.is_empty() && part.len() < 10 && part.bytes().all(|b| b.is_ascii_digit())
    };
    if parts.len() > 3 || !parts.iter().all(is_number) {
        return Err(format!("{number:?} is no number for a build").into());
    }
    Ok(number)
}

/// Only a package with profiles can be uploaded. The store shows the numbers of
/// its version, and the application would show the rest.
fn is_release(version: &str) -> bool {
    !version.contains(['-', '+'])
}

/// What the store calls a program: the team and the identifier.
fn application_identifier(profile: &str) -> Option<&str> {
    let after = profile
        .split("<key>com.apple.application-identifier</key>")
        .nth(1)?;
    let value = after.trim_start().strip_prefix("<string>")?;
    value.split("</string>").next()
}

/// Reads a profile and says for which team it is. One for development, or for
/// another program, is refused here and not by Apple after the upload.
fn team(profile: &Path, identifier: &str) -> Result<String> {
    let text = read(
        Command::new("/usr/bin/security")
            .args(["cms", "-D", "-i"])
            .arg(profile),
    )?;
    team_of(&text, identifier).map_err(|why| format!("{}: {why}", profile.display()).into())
}

fn team_of(profile: &str, identifier: &str) -> std::result::Result<String, String> {
    if profile.contains("<key>ProvisionedDevices</key>") {
        return Err("a profile for the store names no devices".into());
    }
    let found = application_identifier(profile).ok_or("it names no application for macOS")?;
    match found.split_once('.') {
        Some((team, of)) if of == identifier => Ok(team.to_owned()),
        _ => Err(format!("it is for {found}, not for {identifier}")),
    }
}

/// Adds the identifiers of the store to the rights of a program.
fn with_identifiers(rights: &str, team: &str, identifier: &str) -> Result<String> {
    let end = "</dict>\n</plist>";
    if rights.matches(end).count() != 1 {
        return Err("the entitlements have another form".into());
    }
    let more = format!(
        "\t<key>com.apple.application-identifier</key>\n\t<string>{team}.{identifier}</string>\n\
         \t<key>com.apple.developer.team-identifier</key>\n\t<string>{team}</string>\n{end}"
    );
    Ok(rights.replace(end, &more))
}

/// The files with the rights of each program, with the identifiers when there
/// are profiles, and the profiles in their places.
fn rights(root: &Path, bundle: &Path, work: &Path, profiles: Option<&Path>) -> Result<Rights> {
    let mut rights = Rights::sandbox(root);
    let Some(profiles) = profiles else {
        return Ok(rights);
    };
    let to = work.join("rights");
    fs::create_dir_all(&to)?;
    let mut teams = Vec::new();
    for (name, (place, identifier, file)) in ["Sandbox", "Safari", "Share"]
        .into_iter()
        .zip(rights.with_profiles())
    {
        let profile = profiles.join(format!("{identifier}.provisionprofile"));
        let team = team(&profile, identifier)?;
        let text = with_identifiers(&fs::read_to_string(&*file)?, &team, identifier)?;
        *file = to.join(format!("{name}.entitlements"));
        fs::write(&*file, text)?;
        // A copy of the content leaves the mark of a download behind. App Store
        // Connect refuses a package with one.
        let place = bundle
            .join(place)
            .join("Contents/embedded.provisionprofile");
        put(&place, &fs::read(profile)?, false)?;
        teams.push(team);
    }
    if teams.iter().any(|team| *team != teams[0]) {
        return Err("the profiles belong to different teams".into());
    }
    Ok(rights)
}

pub fn store(root: &Path) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("the package for the Mac App Store can only be made on macOS".into());
    }
    let credentials = Credentials::read(|name| std::env::var(name).ok())?;
    let build = Build::read(root, TARGET)?;
    if credentials.is_some() && build.is_dirty {
        return Err("commit the changes first: a signed package names its commit".into());
    }
    let has_profiles = credentials
        .as_ref()
        .is_some_and(|credentials| credentials.profiles.is_some());
    if has_profiles && !is_release(&build.version) {
        return Err(format!("{} is no version for users", build.version).into());
    }
    let commits = git(root, &["rev-list", "--count", "HEAD"])?;
    let number = build_number(std::env::var("VIARETO_BUILD_NUMBER").ok(), &commits)?;
    let folder = folder(root, TARGET);
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    let work = folder.join("work");
    let both = work.join("programs");
    fs::create_dir_all(&both)?;

    let mut built = Vec::new();
    let mut actions = None;
    for (target, architecture) in TARGETS.into_iter().zip(ARCHITECTURES) {
        let (programs, resources) = bundle::sold(root, target, architecture)?;
        built.push(programs);
        // The description of the actions is the same for both.
        actions = Some(resources);
    }
    for program in bundle::PROGRAMS.into_iter().chain([bundle::SHARE_PROGRAM]) {
        let to = both.join(program);
        let mut join = Command::new("/usr/bin/lipo");
        join.arg("-create");
        join.args(built.iter().map(|folder| folder.join(program)));
        run(root, join.arg("-output").arg(&to))?;
        run(root, Command::new("/usr/bin/strip").arg("-x").arg(&to))?;
    }

    let bundle = work.join("Viareto.app");
    bundle::assemble(root, &both, &ARCHITECTURES, &bundle, Edition::Store)?;
    let actions = actions.ok_or("no architecture is named")?;
    bundle::add_actions(root, &actions, &bundle)?;
    let about = bundle.join("Contents/Resources/About");
    notices(root, &about, belongs)?;
    put(
        &about.join("BUILD-INFO.json"),
        build.info()?.as_bytes(),
        false,
    )?;
    let profiles = credentials
        .as_ref()
        .and_then(|credentials| credentials.profiles.as_deref());
    let rights = rights(root, &bundle, &work, profiles)?;
    for part in rights.parts() {
        run(
            root,
            Command::new("/usr/bin/plutil")
                .args(["-replace", "CFBundleVersion", "-string", &number])
                .arg(bundle.join(part).join("Contents/Info.plist")),
        )?;
    }
    let signature = match &credentials {
        Some(credentials) => Signature::Identity(credentials.identity.clone()),
        None => Signature::Limited,
    };
    bundle::sign_with(root, &bundle, &signature, &rights)?;

    let name = name(&build.version, &number, credentials.as_ref());
    let package = folder.join(&name);
    let mut product = Command::new("/usr/bin/productbuild");
    if let Some(credentials) = &credentials {
        product.args(["--sign", &credentials.installer]);
    }
    run(
        root,
        product
            .arg("--component")
            .arg(&bundle)
            .arg("/Applications")
            .arg(&package),
    )?;
    let mut check = Command::new("/bin/bash");
    check
        .arg("xtask/src/verify-store.sh")
        .arg(&package)
        .arg(&number);
    if profiles.is_some() {
        check.arg(work.join("rights"));
    }
    run(root, &mut check)?;
    fs::remove_dir_all(&work)?;
    let sum = format!("{}  {}\n", hash(&package)?, name_of(&package)?);
    fs::write(folder.join(format!("{name}.sha256")), sum)?;
    println!("{}", package.display());
    Ok(())
}

/// The name says what is missing for an upload.
fn name(version: &str, number: &str, credentials: Option<&Credentials>) -> String {
    let what = match credentials {
        None => "-unsigned",
        Some(Credentials { profiles: None, .. }) => "-without-profiles",
        Some(_) => "",
    };
    format!("Viareto-{version}-{number}{what}.pkg")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "<dict><key>Entitlements</key><dict>\
        <key>com.apple.application-identifier</key>\n\t\t<string>TEAM123456.com.stokaro.viareto</string>\
        </dict></dict>";

    #[test]
    fn a_version_in_development_is_not_for_the_store() {
        assert!(is_release("1.0.0"));
        assert!(!is_release("1.1.0-dev"));
        assert!(!is_release("1.0.0+local"));
    }

    #[test]
    fn a_profile_must_be_for_this_program_and_the_store() {
        let id = "com.stokaro.viareto";
        assert_eq!(team_of(PROFILE, id).unwrap(), "TEAM123456");
        let error = team_of(PROFILE, "com.stokaro.viareto.share").unwrap_err();
        assert!(
            error.contains("not for com.stokaro.viareto.share"),
            "{error}"
        );
        let development = format!("{PROFILE}<key>ProvisionedDevices</key>");
        assert!(team_of(&development, id).is_err());
        // A profile for iOS has the key without "com.apple.".
        let phone = PROFILE.replace("com.apple.application", "application");
        assert!(team_of(&phone, id).is_err());
        let any = PROFILE.replace("com.stokaro.viareto", "*");
        assert!(team_of(&any, id).is_err());
    }

    #[test]
    fn the_identifiers_come_to_the_rights_and_take_none_away() {
        let root = crate::workspace_root().unwrap();
        let mut rights = Rights::sandbox(&root);
        for (_, identifier, file) in rights.with_profiles() {
            let before = fs::read_to_string(&*file).unwrap();
            let after = with_identifiers(&before, "TEAM", identifier).unwrap();
            assert!(after.contains(&format!("<string>TEAM.{identifier}</string>")));
            for line in before.lines() {
                assert!(after.contains(line), "{line}");
            }
        }
        assert!(with_identifiers("<dict/>", "TEAM", "a").is_err());
    }

    #[test]
    fn a_build_has_a_number_that_macos_takes() {
        let number = |given: &str| build_number(Some(given.to_owned()), "451");
        assert_eq!(build_number(None, "451").unwrap(), "451");
        assert_eq!(number("").unwrap(), "451");
        assert_eq!(number("12.3").unwrap(), "12.3");
        for wrong in ["1.2.3.4", "1-dev", "1..2", "12345678901"] {
            assert!(number(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_name_says_what_is_missing_for_an_upload() {
        let read = |names: &[&str]| {
            Credentials::read(|name| names.contains(&name).then(|| "value".to_owned()))
        };
        let [identity, installer, profiles] = [
            "VIARETO_STORE_IDENTITY",
            "VIARETO_STORE_INSTALLER",
            "VIARETO_STORE_PROFILES",
        ];
        let name = |names: &[&str]| name("1.2.3", "7", read(names).unwrap().as_ref());
        assert_eq!(name(&[]), "Viareto-1.2.3-7-unsigned.pkg");
        assert_eq!(
            name(&[identity, installer]),
            "Viareto-1.2.3-7-without-profiles.pkg"
        );
        assert_eq!(
            name(&[identity, installer, profiles]),
            "Viareto-1.2.3-7.pkg"
        );
        assert!(read(&[identity]).is_err());
        assert!(read(&[profiles]).is_err());
    }
}
