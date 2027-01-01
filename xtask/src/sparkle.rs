//! Sparkle, the updater of the direct download for the Mac.
//!
//! `paddle-package` puts its framework and its settings into the application.
//! `update-feed` signs what the website serves about a new version. No other
//! command uses this module, so no other edition gets an updater.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use crate::bundle::{OLDEST, Signature, sign_one};
use crate::package::hash;
use crate::{Result, read, run, runtime, target_folder};

const VERSION: &str = "2.11.2";
const SHA256: &str = "5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528";

/// Every copy of Viareto asks here, so this address can never change.
const FEED: &str = "https://viareto.com/updates/mac.xml";
const RELEASES: &str = "https://github.com/stokaro/viareto/releases/download";
const CHANGES: &str = "https://viareto.com/changelog";
const PAGE: &str = "https://viareto.com/";
/// The name of the signing key in the keychain of the owner.
const ACCOUNT: &str = "viareto";
/// The example in the documentation of Sparkle. Somebody may have its private
/// half.
const EXAMPLE: &str = "pfIShU4dEXqPd5ObYNfDBiQWcXozk7estwzTnF9BamQ=";
/// For a build without one, which `release/paddle/check-updates.sh` can serve.
const TEST_FEED: &str = "http://localhost:8043/mac.xml";

pub const INSIDE: &str = "Contents/Frameworks/Sparkle.framework";
/// What an application outside the App Sandbox does not need, and what only a
/// compiler reads.
const LEFT_OUT: [&str; 4] = ["XPCServices", "Headers", "PrivateHeaders", "Modules"];
/// An unsigned test build has no team, so macOS would refuse the framework.
const TEST_RIGHTS: &str = "release/paddle/Test.entitlements";
const NOTES: &str = "release/notes";
const LANGUAGES: [&str; 2] = ["en", "ru"];

/// Brings the distribution with the framework and the tools to the target
/// folder, once.
pub fn distribution(root: &Path) -> Result<PathBuf> {
    let folder = target_folder(root).join("sparkle").join(VERSION);
    if folder.is_dir() {
        return Ok(folder);
    }
    let partial = folder.with_extension("partial");
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    fs::create_dir_all(&partial)?;
    let archive = partial.join("Sparkle.tar.xz");
    let link = format!(
        "https://github.com/sparkle-project/Sparkle/releases/download/{VERSION}/Sparkle-{VERSION}.tar.xz"
    );
    runtime::fetch(root, &link, SHA256, &archive)?;
    let files = ["./Sparkle.framework", "./bin", "./LICENSE"];
    runtime::unpack(root, &archive, &partial, &files)?;
    fs::remove_file(archive)?;
    fs::rename(&partial, &folder)?;
    Ok(folder)
}

/// What the application knows about its updates.
#[derive(Debug)]
pub struct Updates {
    feed: String,
    key: String,
    is_live: bool,
}

impl Updates {
    pub fn read(is_live: bool) -> Result<Updates> {
        Updates::new(is_live, |name| std::env::var(name).ok())
    }

    fn new(is_live: bool, variable: impl Fn(&str) -> Option<String>) -> Result<Updates> {
        let variable = |name: &str| variable(name).filter(|value| !value.is_empty());
        let feed = match variable("VIARETO_UPDATE_FEED") {
            Some(_) if is_live => {
                return Err(format!("a live build always asks {FEED}").into());
            }
            Some(feed) if !is_test_feed(&feed) => {
                return Err("VIARETO_UPDATE_FEED must be http://localhost:PORT/NAME.xml".into());
            }
            Some(feed) => feed,
            None if is_live => FEED.to_owned(),
            None => TEST_FEED.to_owned(),
        };
        let key = variable("VIARETO_UPDATE_PUBLIC_KEY").unwrap_or_default();
        if !is_key(&key) || (is_live && key == EXAMPLE) {
            return Err(
                "set VIARETO_UPDATE_PUBLIC_KEY to the public key that Sparkle's generate_keys prints"
                    .into(),
            );
        }
        Ok(Updates { feed, key, is_live })
    }

    /// Puts the settings of Sparkle into the property list.
    fn fill(&self, info: &str) -> Result<String> {
        let (before, after) = info
            .rsplit_once("</dict>")
            .ok_or("the property list has no end")?;
        if info.contains("<key>SU") {
            return Err("the property list has settings of Sparkle already".into());
        }
        let text =
            |key: &str, value: &str| format!("\t<key>{key}</key>\n\t<string>{value}</string>\n");
        let switch = |key: &str, on: bool| format!("\t<key>{key}</key>\n\t<{on}/>\n");
        let mut settings = text("SUFeedURL", &self.feed);
        settings += &text("SUPublicEDKey", &self.key);
        // Whoever can change the website still cannot offer anything.
        settings += &switch("SURequireSignedFeed", true);
        settings += &switch("SURequireFeedBundleIdentifier", true);
        settings += &switch("SUVerifyUpdateBeforeExtraction", true);
        // The user sees what is new and confirms each version.
        settings += &switch("SUAllowsAutomaticUpdates", false);
        settings += &switch("SUEnableSystemProfiling", false);
        if !self.is_live {
            settings += "\t<key>NSAppTransportSecurity</key>\n\t<dict>\n\t\t<key>NSAllowsLocalNetworking</key>\n\t\t<true/>\n\t</dict>\n";
        }
        Ok(format!(
            "{before}{settings}{after}",
            after = format_args!("</dict>{after}")
        ))
    }

    /// Adds the framework and the settings to an application without a signature.
    pub fn embed(&self, root: &Path, bundle: &Path) -> Result<()> {
        let info = bundle.join("Contents/Info.plist");
        fs::write(&info, self.fill(&fs::read_to_string(&info)?)?)?;
        let framework = bundle.join(INSIDE);
        run(
            root,
            Command::new("/usr/bin/ditto")
                .arg(distribution(root)?.join("Sparkle.framework"))
                .arg(&framework),
        )?;
        for name in LEFT_OUT {
            fs::remove_file(framework.join(name))?;
            fs::remove_dir_all(framework.join("Versions/B").join(name))?;
        }
        Ok(())
    }
}

/// Signs the framework from the inside to the outside, before the application.
pub fn sign(root: &Path, bundle: &Path, signature: &Signature) -> Result<()> {
    let framework = bundle.join(INSIDE);
    for part in ["Versions/B/Autoupdate", "Versions/B/Updater.app", ""] {
        sign_one(root, &framework.join(part), &[], signature)?;
    }
    Ok(())
}

/// Signs a test build again, so that it may load the framework.
pub fn sign_test(root: &Path, bundle: &Path) -> Result<()> {
    sign_one(
        root,
        bundle,
        &["--entitlements", TEST_RIGHTS],
        &Signature::Limited,
    )
}

fn is_key(key: &str) -> bool {
    // 32 bytes in Base64.
    key.len() == 44
        && key.ends_with('=')
        && key[..43]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
        && key[..43].bytes().any(|byte| byte != b'A')
}

fn is_test_feed(feed: &str) -> bool {
    let Some((port, name)) = feed
        .strip_prefix("http://localhost:")
        .and_then(|rest| rest.split_once('/'))
    else {
        return false;
    };
    port.parse::<u16>().is_ok_and(|port| port > 1023)
        && name.ends_with(".xml")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'))
}

/// What the users read about a version, in one language. The first line is the
/// heading that the window of the updater shows.
fn notes(root: &Path, version: &str, language: &str) -> Result<String> {
    let file = root
        .join(NOTES)
        .join(version)
        .join(format!("{language}.md"));
    let text = fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    let heading = format!("# Viareto {version}\n");
    match text.strip_prefix(&heading).map(str::trim) {
        Some(body) if !body.is_empty() => Ok(text),
        _ => Err(format!(
            "{} needs the heading \"# Viareto {version}\" and a text",
            file.display()
        )
        .into()),
    }
}

/// Where the files of a release will be.
struct Places {
    /// The folder of the feed and the notes.
    site: String,
    /// The folder of the disk image.
    image: String,
}

fn places(feed: &str, is_live: bool, version: &str) -> Result<Places> {
    let (site, _) = feed.rsplit_once('/').ok_or("the feed has no folder")?;
    let site = format!("{site}/");
    Ok(Places {
        image: if is_live {
            format!("{RELEASES}/v{version}/")
        } else {
            site.clone()
        },
        site,
    })
}

/// Writes the feed with the newest version, its notes and a record for the
/// page with all changes. It uploads nothing.
pub fn feed(root: &Path, folder: &Path, image: &Path, version: &str, is_live: bool) -> Result<()> {
    let feed = if is_live { FEED } else { TEST_FEED }.to_owned();
    let feed = match std::env::var("VIARETO_UPDATE_FEED") {
        Ok(test) if !is_live && is_test_feed(&test) => test,
        _ => feed,
    };
    let places = places(&feed, is_live, version)?;
    let key = std::env::var("VIARETO_UPDATE_KEY_FILE").ok();
    if is_live && key.is_some() {
        return Err("the live key stays in the keychain; unset VIARETO_UPDATE_KEY_FILE".into());
    }
    let signer = match &key {
        Some(file) => ["--ed-key-file", file],
        None => ["--account", ACCOUNT],
    };
    let tools = distribution(root)?.join("bin");
    let website = folder.join("website");
    if website.exists() {
        fs::remove_dir_all(&website)?;
    }
    let updates = website.join("updates");
    fs::create_dir_all(&updates)?;
    let name = image
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the image has no name")?;
    let stem = name.strip_suffix(".dmg").ok_or("expected a disk image")?;
    let mut texts = serde_json::Map::new();
    for language in LANGUAGES {
        let text = notes(root, version, language)?;
        fs::write(updates.join(format!("{stem}.{language}.md")), &text)?;
        let body = text.split_once('\n').map_or("", |(_, body)| body.trim());
        texts.insert(language.to_owned(), body.into());
    }
    let copy = updates.join(name);
    fs::copy(image, &copy)?;
    run(
        root,
        Command::new(tools.join("generate_appcast"))
            .args(signer)
            .args(["--download-url-prefix", &places.image])
            .args(["--release-notes-url-prefix", &places.site])
            .args(["--full-release-notes-url", CHANGES, "--link", PAGE])
            .args(["--maximum-versions", "1", "--maximum-deltas", "0"])
            .arg(&updates),
    )?;
    let xml = updates.join(feed.rsplit('/').next().unwrap_or_default());
    run(
        root,
        Command::new(tools.join("sign_update"))
            .arg("--verify")
            .args(signer)
            .arg(&xml),
    )?;
    check_feed(&fs::read_to_string(&xml)?, &places, stem, version)?;
    fs::remove_file(copy)?;
    let record = json!({
        "version": version,
        "date": read(Command::new("/bin/date").args(["-u", "+%Y-%m-%d"]))?,
        "image": format!("{}{name}", places.image),
        "size": fs::metadata(image)?.len(),
        "sha256": hash(image)?,
        "macos": OLDEST,
        "notes": texts,
    });
    let changes = website.join("changelog");
    fs::create_dir_all(&changes)?;
    fs::write(
        changes.join(format!("{version}.json")),
        serde_json::to_string_pretty(&record)? + "\n",
    )?;
    println!("{}", website.display());
    Ok(())
}

/// A mistake here would reach every copy of Viareto.
fn check_feed(feed: &str, places: &Places, stem: &str, version: &str) -> Result<()> {
    let wanted = [
        format!("<sparkle:version>{version}</sparkle:version>"),
        format!("<sparkle:minimumSystemVersion>{OLDEST}</sparkle:minimumSystemVersion>"),
        format!("url=\"{}{stem}.dmg\"", places.image),
        format!(">{}{stem}.en.md</sparkle:releaseNotesLink>", places.site),
        format!(">{}{stem}.ru.md</sparkle:releaseNotesLink>", places.site),
        format!("<sparkle:fullReleaseNotesLink>{CHANGES}<"),
        "<sparkle:bundleIdentifier>com.stokaro.viareto<".to_owned(),
    ];
    for part in wanted {
        if feed.matches(&part).count() != 1 {
            return Err(format!("the feed has no {part}").into());
        }
    }
    // The image, both notes and the feed itself.
    if feed.matches("edSignature").count() != 4 {
        return Err("a part of the feed has no signature".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "3UoM0J3xJ2eQZJ5yS8n1r6Kk4bYt7wPq9vXcVbNm1As=";

    fn read(is_live: bool, variables: &[(&str, &str)]) -> Result<Updates> {
        Updates::new(is_live, |name| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn a_live_build_has_one_feed_and_a_real_key() {
        let key = ("VIARETO_UPDATE_PUBLIC_KEY", KEY);
        let live = read(true, &[key]).unwrap();
        assert_eq!(live.feed, FEED);
        let other = ("VIARETO_UPDATE_FEED", "http://localhost:8043/mac.xml");
        assert!(read(true, &[key, other]).is_err());
        assert_eq!(read(false, &[key, other]).unwrap().feed, other.1);
        for feed in [
            "https://viareto.com/updates/mac.xml",
            "http://localhost/mac.xml",
            "http://localhost:80/mac.xml",
            "http://localhost:8043/a/mac.xml",
            "http://localhost:8043/mac.xml</string>",
            "http://localhost.example:8043/mac.xml",
        ] {
            assert!(
                read(false, &[key, ("VIARETO_UPDATE_FEED", feed)]).is_err(),
                "{feed}"
            );
        }
        let example = ("VIARETO_UPDATE_PUBLIC_KEY", EXAMPLE);
        assert!(read(false, &[example]).is_ok() && read(true, &[example]).is_err());
        let short = &KEY[1..];
        let empty = format!("{}=", "A".repeat(43));
        for bad in ["", "key", short, empty.as_str(), &KEY.replace('U', "<")] {
            assert!(
                read(true, &[("VIARETO_UPDATE_PUBLIC_KEY", bad)]).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_settings_ask_for_signatures_and_for_the_user() {
        let info = include_str!("../../apps/viareto/macos/Info.plist");
        let key = ("VIARETO_UPDATE_PUBLIC_KEY", KEY);
        let live = read(true, &[key]).unwrap().fill(info).unwrap();
        for line in [
            &format!("<key>SUFeedURL</key>\n\t<string>{FEED}</string>"),
            &format!("<key>SUPublicEDKey</key>\n\t<string>{KEY}</string>"),
            "<key>SURequireSignedFeed</key>\n\t<true/>",
            "<key>SURequireFeedBundleIdentifier</key>\n\t<true/>",
            "<key>SUVerifyUpdateBeforeExtraction</key>\n\t<true/>",
            "<key>SUAllowsAutomaticUpdates</key>\n\t<false/>",
            "<key>SUEnableSystemProfiling</key>\n\t<false/>",
        ] {
            assert!(live.contains(line), "{line}");
        }
        // Without this key Sparkle asks the user before the first check.
        assert!(!live.contains("SUEnableAutomaticChecks"));
        assert!(!live.contains("NSAppTransportSecurity"));
        assert!(live.trim_end().ends_with("</dict>\n</plist>"));
        let test = read(false, &[key]).unwrap();
        assert!(test.fill(info).unwrap().contains("NSAllowsLocalNetworking"));
        assert!(test.fill(&live).is_err());
        // Every other edition is made from this file as it is.
        assert!(!info.contains("<key>SU"));
    }

    #[test]
    fn the_files_of_a_release_are_where_the_feed_says() {
        let live = places(FEED, true, "1.0.1").unwrap();
        assert_eq!(live.site, "https://viareto.com/updates/");
        assert_eq!(
            live.image,
            "https://github.com/stokaro/viareto/releases/download/v1.0.1/"
        );
        let test = places(TEST_FEED, false, "1.0.1").unwrap();
        assert_eq!(test.image, "http://localhost:8043/");
        assert_eq!(test.site, test.image);
        assert!(check_feed("<rss/>", &live, "Viareto-1.0.1-paddle", "1.0.1").is_err());
    }

    #[test]
    fn this_version_has_notes_in_every_language() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for language in LANGUAGES {
            notes(root, env!("CARGO_PKG_VERSION"), language).unwrap();
        }
        assert!(notes(root, "0.0.1", "en").is_err());
    }
}
