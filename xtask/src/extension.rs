//! The packages of the browser extension for the stores.
//!
//! `extensions/browser` runs as it is in a browser of either family, with a
//! warning about the other one's fields. A package has only the fields of its
//! family, and the version of the workspace.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::Result;

const FOLDER: &str = "extensions/browser";
const MANIFEST: &str = "manifest.json";

/// What a family does not know in the manifest: a JSON pointer to an object or
/// a list, and the name in it.
type Foreign = &'static [(&'static str, &'static str)];

const FAMILIES: [(&str, Foreign); 2] = [
    (
        "chromium",
        &[
            ("", "browser_specific_settings"),
            ("/background", "scripts"),
            // The store gives the identity.
            ("", "key"),
            ("/permissions", "webRequest"),
            ("/permissions", "webRequestBlocking"),
            // Only Firefox has containers.
            ("/optional_permissions", "cookies"),
            ("", "protocol_handlers"),
        ],
    ),
    (
        "firefox",
        &[
            ("", "minimum_chrome_version"),
            ("/browser_specific_settings", "safari"),
            ("/background", "service_worker"),
            ("", "key"),
            ("", "incognito"),
            ("", "web_accessible_resources"),
            ("/permissions", "declarativeNetRequestWithHostAccess"),
        ],
    ),
];

/// Safari takes the extension from the application, not from an archive. It
/// cannot hold a link, so it gets nothing that is for that.
const SAFARI: Foreign = &[
    ("", "minimum_chrome_version"),
    ("/browser_specific_settings", "gecko"),
    ("/background", "scripts"),
    ("", "key"),
    ("", "incognito"),
    ("", "options_ui"),
    ("", "optional_permissions"),
    ("", "protocol_handlers"),
    ("", "optional_host_permissions"),
    ("", "web_accessible_resources"),
    ("/permissions", "declarativeNetRequestWithHostAccess"),
    ("/permissions", "storage"),
    ("/permissions", "webRequest"),
    ("/permissions", "webRequestBlocking"),
];

/// A name in the package, with the content.
type File = (String, Vec<u8>);

pub fn extension(root: &Path) -> Result<()> {
    let folder = root.join("target/extension");
    fs::create_dir_all(&folder)?;
    let version = version(env!("CARGO_PKG_VERSION"));
    for (family, foreign) in FAMILIES {
        let package = folder.join(format!("viareto-{family}-{version}.zip"));
        fs::write(&package, zip(&files(root, foreign, version)?)?)?;
        println!("{}", package.display());
    }
    Ok(())
}

/// Puts the files of the extension for Safari into `folder`.
pub fn safari(root: &Path, folder: &Path) -> Result<()> {
    for (name, content) in files(root, SAFARI, version(env!("CARGO_PKG_VERSION")))? {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap_or(folder))?;
        fs::write(file, content)?;
    }
    Ok(())
}

/// The stores take numbers only.
fn version(version: &str) -> &str {
    version.split(['-', '+']).next().unwrap_or(version)
}

fn files(root: &Path, foreign: Foreign, version: &str) -> Result<Vec<File>> {
    let folder = root.join(FOLDER);
    let mut manifest: Value = serde_json::from_slice(&fs::read(folder.join(MANIFEST))?)?;
    for (parent, name) in foreign {
        let removed = match manifest.pointer_mut(parent) {
            Some(Value::Object(fields)) => fields.remove(*name).is_some(),
            Some(Value::Array(names)) => {
                let before = names.len();
                names.retain(|other| other != name);
                names.len() < before
            }
            _ => false,
        };
        if !removed {
            return Err(format!("{MANIFEST} has no {parent}/{name}").into());
        }
    }
    manifest["version"] = version.into();
    let mut files = vec![
        (
            MANIFEST.to_owned(),
            serde_json::to_string_pretty(&manifest)?.into_bytes(),
        ),
        ("LICENSE".to_owned(), fs::read(root.join("LICENSE"))?),
    ];
    for (part, ending) in [
        ("icons", "png"),
        ("src", "js"),
        ("src", "html"),
        ("src", "css"),
    ] {
        let mut names: Vec<String> = fs::read_dir(folder.join(part))?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(&format!(".{ending}")))
            .collect();
        names.sort();
        for name in names {
            let content = fs::read(folder.join(part).join(&name))?;
            files.push((format!("{part}/{name}"), content));
        }
    }
    Ok(files)
}

/// An archive without compression. The same files give the same bytes.
fn zip(files: &[File]) -> Result<Vec<u8>> {
    const VERSION: u16 = 20;
    const NAMES_ARE_UTF8: u16 = 1 << 11;
    /// 1 January 1980, midnight.
    const TIME: [u8; 4] = [0, 0, 0x21, 0];
    let mut archive = Vec::new();
    let mut directory = Vec::new();
    for (name, content) in files {
        let offset = u32::try_from(archive.len())?;
        let size = u32::try_from(content.len())?.to_le_bytes();
        // The part that both the header and the directory have.
        let mut about = Vec::new();
        about.extend(VERSION.to_le_bytes());
        about.extend(NAMES_ARE_UTF8.to_le_bytes());
        about.extend(0_u16.to_le_bytes());
        about.extend(TIME);
        about.extend(crc32(content).to_le_bytes());
        about.extend(size);
        about.extend(size);
        about.extend(u16::try_from(name.len())?.to_le_bytes());
        about.extend(0_u16.to_le_bytes());

        archive.extend(b"PK\x03\x04");
        archive.extend(&about);
        archive.extend(name.as_bytes());
        archive.extend(content);

        directory.extend(b"PK\x01\x02");
        directory.extend(VERSION.to_le_bytes());
        directory.extend(&about);
        // No comment, one disk, no attributes.
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let count = u16::try_from(files.len())?.to_le_bytes();
    let offset = u32::try_from(archive.len())?;
    let size = u32::try_from(directory.len())?;
    archive.extend(directory);
    archive.extend(b"PK\x05\x06");
    archive.extend([0; 4]);
    archive.extend(count);
    archive.extend(count);
    archive.extend(size.to_le_bytes());
    archive.extend(offset.to_le_bytes());
    archive.extend([0; 2]);
    Ok(archive)
}

fn crc32(content: &[u8]) -> u32 {
    !content.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(family: &str) -> (Value, Vec<String>) {
        let root = crate::workspace_root().unwrap();
        let known = FAMILIES.iter().find(|(name, _)| *name == family);
        let foreign = known.map_or(SAFARI, |(_, foreign)| *foreign);
        let files = files(&root, foreign, "1.2.3").unwrap();
        let manifest = serde_json::from_slice(&files[0].1).unwrap();
        (manifest, files.into_iter().map(|(name, _)| name).collect())
    }

    #[test]
    fn a_package_has_the_fields_of_its_family() {
        let (chromium, _) = package("chromium");
        assert_eq!(chromium["version"], "1.2.3");
        assert!(chromium["background"]["service_worker"].is_string());
        assert!(chromium["background"]["scripts"].is_null());
        assert!(chromium["browser_specific_settings"].is_null());
        assert!(chromium["protocol_handlers"].is_null());
        assert_eq!(
            chromium["optional_permissions"],
            serde_json::json!(["nativeMessaging"])
        );
        let (firefox, _) = package("firefox");
        assert!(firefox["background"]["scripts"].is_array());
        assert!(firefox["background"]["service_worker"].is_null());
        assert!(firefox["browser_specific_settings"]["gecko"]["id"].is_string());
        assert!(firefox["browser_specific_settings"]["safari"].is_null());
        let handler = &firefox["protocol_handlers"][0]["protocol"];
        assert_eq!(handler, "ext+viareto");
        let (safari, _) = package("safari");
        assert!(safari["background"]["service_worker"].is_string());
        assert!(safari["browser_specific_settings"]["gecko"].is_null());
        assert!(safari["protocol_handlers"].is_null());
        for manifest in [chromium, firefox, safari] {
            // The click brings the address of the page, and nothing reads it.
            let permissions = manifest["permissions"].as_array().unwrap();
            assert_eq!(permissions[..2], ["activeTab", "contextMenus"]);
            // Every site is a question of the browser to the user.
            assert!(manifest["host_permissions"].is_null());
            assert!(manifest["content_scripts"].is_null());
            assert!(manifest["key"].is_null());
        }
    }

    #[test]
    fn a_package_has_every_file_the_manifest_names() {
        let (manifest, names) = package("chromium");
        let icons = manifest["icons"].as_object().unwrap().values();
        let action = manifest["action"]["default_icon"].as_object().unwrap();
        for file in icons
            .chain(action.values())
            .chain([&manifest["background"]["service_worker"]])
        {
            let file = file.as_str().unwrap().to_owned();
            assert!(names.contains(&file), "{file} is missing in {names:?}");
        }
        assert!(!names.iter().any(|name| name.contains("test")));
    }

    #[test]
    fn an_archive_can_be_found_from_its_end() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let archive = zip(&[("a.txt".into(), b"one".into()), ("b".into(), Vec::new())]).unwrap();
        let end = archive.len() - 22;
        assert_eq!(&archive[end..end + 4], b"PK\x05\x06");
        assert_eq!(archive[end + 10], 2);
        let number =
            |at: usize| u32::from_le_bytes(archive[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(number(end + 12) + number(end + 16), end);
        assert_eq!(&archive[number(end + 16)..][..4], b"PK\x01\x02");
    }

    #[test]
    fn a_version_for_a_store_has_numbers_only() {
        assert_eq!(version("0.1.0-dev"), "0.1.0");
        assert_eq!(version("2.0.1"), "2.0.1");
    }
}
