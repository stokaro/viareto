//! The licenses of the crates that Viareto is built from.
//!
//! `notices-sync` asks cargo-about which crates the builds for the supported
//! targets need and which license of each one Viareto uses. It fails when
//! `about.toml` does not accept one. Then it collects the texts that the
//! crates carry. `notices` only compares hashes, so that a build needs
//! neither cargo-about nor the sources.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::Result;

const PAGE: &str = "licenses/dependencies.md";
const SNAPSHOT: &str = "licenses/dependencies.lock.json";
/// The texts for crates that carry none.
const UPSTREAM: &str = "licenses/upstream.json";
const TARGETS: &str = "release/targets.json";
const GENERATOR: &str = "cargo-about 0.9.3";

const STARTS: &[&str] = &[
    "LICENSE",
    "LICENCE",
    "UNLICENSE",
    "COPYING",
    "COPYRIGHT",
    "NOTICE",
    "THIRDPARTYNOTICES",
];

/// Compares the snapshot with the files it was made from.
pub fn check(root: &Path) -> Result<()> {
    let text = fs::read(root.join(SNAPSHOT)).map_err(|error| format!("{SNAPSHOT}: {error}"))?;
    let snapshot: Value = serde_json::from_slice(&text)?;
    let recorded: BTreeMap<String, String> = serde_json::from_value(snapshot["files"].clone())?;
    let found = hashes(root)?;
    let names: BTreeSet<&String> = recorded.keys().chain(found.keys()).collect();
    let changed: Vec<&str> = names
        .into_iter()
        .filter(|name| recorded.get(*name) != found.get(*name))
        .map(String::as_str)
        .collect();
    if changed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{PAGE} is older than {}; run cargo xtask notices-sync, see licenses/README.md",
            changed.join(", ")
        )
        .into())
    }
}

/// Writes the page and its snapshot again.
pub fn sync(root: &Path) -> Result<()> {
    let crates = crates(&about(root)?, &upstream(root)?)?;
    fs::write(root.join(PAGE), page(&crates))?;
    let snapshot = json!({ "generator": GENERATOR, "files": hashes(root)? });
    let text = serde_json::to_string_pretty(&snapshot)? + "\n";
    fs::write(root.join(SNAPSHOT), text)?;
    println!("wrote {PAGE} for {} crates", crates.len());
    Ok(())
}

/// What the page depends on, and the page.
fn hashes(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut names: Vec<String> = ["Cargo.lock", "Cargo.toml", "xtask/Cargo.toml"]
        .into_iter()
        .chain(["about.toml", TARGETS, UPSTREAM, PAGE])
        .map(str::to_owned)
        .collect();
    for folder in ["apps", "crates"] {
        for entry in fs::read_dir(root.join(folder))? {
            let name = entry?.file_name().into_string().map_err(|_| folder)?;
            let manifest = format!("{folder}/{name}/Cargo.toml");
            if root.join(&manifest).is_file() {
                names.push(manifest);
            }
        }
    }
    names.extend(upstream(root)?.into_iter().map(|text| text.file));
    names
        .into_iter()
        .map(|name| {
            let content =
                fs::read_to_string(root.join(&name)).map_err(|error| format!("{name}: {error}"))?;
            // A checkout on Windows may have other line ends.
            let content = content.replace("\r\n", "\n");
            let hash = Sha256::digest(content);
            let hash = hash.iter().map(|byte| format!("{byte:02x}")).collect();
            Ok((name, hash))
        })
        .collect()
}

/// What cargo-about says about the locked dependencies of all targets.
fn about(root: &Path) -> Result<Value> {
    let targets = fs::read_to_string(root.join(TARGETS))?;
    let targets: Value = serde_json::from_str(&targets)?;
    let targets = targets["targets"].as_array().ok_or(TARGETS)?;
    let targets = targets
        .iter()
        .filter_map(|target| target["target"].as_str())
        .flat_map(|target| ["--target", target]);
    let program = |arguments: &[&str]| {
        let mut command = Command::new("cargo-about");
        command.current_dir(root).args(arguments);
        command
    };
    let version = program(&["--version"])
        .output()
        .map_err(|error| format!("{GENERATOR} is needed, see licenses/README.md: {error}"))?;
    let version = String::from_utf8(version.stdout)?;
    if version.trim() != GENERATOR {
        return Err(format!("{GENERATOR} is needed, this is {}", version.trim()).into());
    }
    let output = program(&["generate", "--frozen", "--workspace", "--all-features"])
        .args(["--fail", "--format", "json"])
        .args(targets)
        .output()?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo-about failed:\n{said}").into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// A text from the repository of a project, for the crates that lack it.
struct Upstream {
    file: String,
    text: String,
    /// `name version`
    crates: Vec<String>,
}

fn upstream(root: &Path) -> Result<Vec<Upstream>> {
    let list =
        fs::read_to_string(root.join(UPSTREAM)).map_err(|error| format!("{UPSTREAM}: {error}"))?;
    let list: Value = serde_json::from_str(&list)?;
    let texts = list["texts"].as_array().ok_or(UPSTREAM)?;
    texts
        .iter()
        .map(|entry| {
            let file = entry["file"].as_str().ok_or(UPSTREAM)?.to_owned();
            let text =
                fs::read_to_string(root.join(&file)).map_err(|error| format!("{file}: {error}"))?;
            let crates = serde_json::from_value(entry["crates"].clone())?;
            Ok(Upstream { file, text, crates })
        })
        .collect()
}

#[derive(Debug, PartialEq)]
struct Crate {
    name: String,
    version: String,
    /// The expression in its manifest.
    offers: String,
    /// What Viareto uses of it.
    used: BTreeSet<String>,
    /// Where each text comes from, and the text.
    texts: Vec<(String, String)>,
}

fn crates(about: &Value, upstream: &[Upstream]) -> Result<Vec<Crate>> {
    let mut used: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for license in about["licenses"].as_array().ok_or("no licenses")? {
        let id = license["id"].as_str().ok_or("a license has no id")?;
        for user in license["used_by"].as_array().ok_or("no crates")? {
            let package = user["crate"]["id"].as_str().ok_or("a crate has no id")?;
            used.entry(package).or_default().insert(id.to_owned());
        }
    }
    let mut found = Vec::new();
    let mut without = Vec::new();
    let mut given = BTreeSet::new();
    for entry in about["crates"].as_array().ok_or("no crates")? {
        let package = &entry["package"];
        // The ones of the workspace have no source.
        if package["source"].is_null() {
            continue;
        }
        let text = |field: &str| {
            let value = package[field].as_str();
            value.ok_or_else(|| format!("a crate has no {field}"))
        };
        let (name, version) = (text("name")?, text("version")?);
        let folder = Path::new(text("manifest_path")?);
        let folder = folder.parent().ok_or("a manifest has no folder")?;
        let mut texts = carried(folder)?;
        let own = format!("{name} {version}");
        let is_license = |(file, _): &(String, String)| {
            let is_other = ["COPYRIGHT", "NOTICE", "THIRD"];
            !is_other.iter().any(|start| starts_with(file, start))
                && (!file.contains('/') || starts_with(file, "LICENSES/"))
        };
        if !texts.iter().any(is_license) {
            let before = texts.len();
            for text in upstream.iter().filter(|text| text.crates.contains(&own)) {
                texts.push((text.file.clone(), text.text.clone()));
            }
            if texts.len() == before {
                without.push(own.clone());
            }
            given.insert(own);
        }
        found.push(Crate {
            name: name.to_owned(),
            version: version.to_owned(),
            offers: entry["license"].as_str().unwrap_or_default().to_owned(),
            used: used.remove(text("id")?).ok_or("a crate has no license")?,
            texts,
        });
    }
    if !without.is_empty() {
        return Err(format!(
            "these crates carry no license text, add the one of their project to {UPSTREAM}: {}",
            without.join(", ")
        )
        .into());
    }
    let mut listed = upstream.iter().flat_map(|text| &text.crates);
    if let Some(old) = listed.find(|name| !given.contains(*name)) {
        return Err(format!("{UPSTREAM}: nothing needs the text for {old}").into());
    }
    found.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(found)
}

fn starts_with(file: &str, start: &str) -> bool {
    let head = file.get(..start.len());
    head.is_some_and(|head| head.eq_ignore_ascii_case(start))
}

/// The texts in the folder of a crate, also those of code from others in it.
fn carried(folder: &Path) -> Result<Vec<(String, String)>> {
    let mut texts = Vec::new();
    let mut folders = vec![(PathBuf::new(), false)];
    while let Some((inner, is_all)) = folders.pop() {
        for entry in fs::read_dir(folder.join(&inner))? {
            let entry = entry?;
            let name = entry.file_name().into_string().map_err(|_| "a name")?;
            let path = inner.join(&name);
            if entry.file_type()?.is_dir() {
                folders.push((path, name == "LICENSES"));
                continue;
            }
            let is_code = matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("rs" | "go" | "py" | "c" | "h" | "js" | "html")
            );
            if is_all || (!is_code && STARTS.iter().any(|start| starts_with(&name, start))) {
                let content = fs::read(folder.join(&path))?;
                let content = String::from_utf8_lossy(&content).replace("\r\n", "\n");
                let path = path.to_str().ok_or("a path")?.replace('\\', "/");
                texts.push((path, content));
            }
        }
    }
    texts.sort();
    Ok(texts)
}

fn page(crates: &[Crate]) -> String {
    // Many crates carry the same text, with other line breaks at most.
    let mut texts: Vec<&str> = Vec::new();
    let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
    let mut users: Vec<BTreeSet<String>> = Vec::new();
    let mut rows = String::new();
    for found in crates {
        let mut own = BTreeSet::new();
        for (file, text) in &found.texts {
            let words: Vec<&str> = text.split_whitespace().collect();
            let number = *numbers.entry(words.join(" ")).or_insert_with(|| {
                texts.push(text);
                users.push(BTreeSet::new());
                texts.len()
            });
            own.insert(number);
            let from = match file.starts_with("licenses/upstream/") {
                true => String::new(),
                false => format!(" `{file}`"),
            };
            users[number - 1].insert(format!("{} {}{from}", found.name, found.version));
        }
        let own: Vec<String> = own.iter().map(|n| format!("[{n}](#text-{n})")).collect();
        let used: Vec<&str> = found.used.iter().map(String::as_str).collect();
        let _ = writeln!(
            rows,
            "| {} | {} | {} | {} | {} |",
            found.name,
            found.version,
            found.offers,
            used.join(" AND "),
            own.join(", ")
        );
    }
    let mut page = format!(
        "# Licenses of the Rust dependencies

Written by `cargo xtask notices-sync` with {GENERATOR}. Do not edit it, see [README.md](README.md).

These {} crates take part in a build or a test of Viareto for at least one of the targets in `{TARGETS}`. A package contains only a part of them. \"Offers\" is what the manifest of the crate says, \"Used\" is what Viareto takes of it. The numbers lead to the texts that the crate carries, which can include the license that Viareto does not use and the licenses of code from others.

| Crate | Version | Offers | Used | Texts |
| --- | --- | --- | --- | --- |
{rows}",
        crates.len()
    );
    for (at, (text, users)) in texts.iter().zip(&users).enumerate() {
        let users: Vec<&str> = users.iter().map(String::as_str).collect();
        let text = text.trim_matches('\n').trim_end();
        let _ = write!(
            page,
            "\n## Text {}\n\nFrom {}.\n\n````text\n{text}\n````\n",
            at + 1,
            users.join(", ")
        );
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace with two packages, and a snapshot of it.
    fn workspace() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        for inner in ["apps/one", "crates/two", "xtask", "release", "licenses"] {
            fs::create_dir_all(root.join(inner)).unwrap();
        }
        fs::write(root.join(UPSTREAM), r#"{ "texts": [] }"#).unwrap();
        let manifests = ["Cargo.toml", "xtask/Cargo.toml", "apps/one/Cargo.toml"];
        for name in ["Cargo.lock", "about.toml", TARGETS, PAGE]
            .iter()
            .chain(&manifests)
            .chain(&["crates/two/Cargo.toml"])
        {
            fs::write(root.join(name), format!("{name}\n")).unwrap();
        }
        let snapshot = json!({ "files": hashes(root).unwrap() }).to_string();
        fs::write(root.join(SNAPSHOT), snapshot).unwrap();
        folder
    }

    #[test]
    fn a_change_of_the_dependencies_makes_the_page_old() {
        let folder = workspace();
        let root = folder.path();
        check(root).unwrap();
        // Another line end is no change.
        fs::write(root.join("Cargo.lock"), "Cargo.lock\r\n").unwrap();
        check(root).unwrap();

        for name in ["Cargo.lock", "crates/two/Cargo.toml", "about.toml", PAGE] {
            let before = fs::read(root.join(name)).unwrap();
            fs::write(root.join(name), "something else").unwrap();
            let error = check(root).unwrap_err().to_string();
            assert!(error.contains(&format!("than {name};")), "{error}");
            fs::write(root.join(name), before).unwrap();
        }
        fs::create_dir(root.join("crates/three")).unwrap();
        fs::write(root.join("crates/three/Cargo.toml"), "").unwrap();
        let error = check(root).unwrap_err().to_string();
        assert!(error.contains("than crates/three/Cargo.toml;"), "{error}");
    }

    #[test]
    fn copyleft_is_not_accepted() {
        let list = include_str!("../../about.toml");
        for license in ["GPL", "MPL", "EUPL", "CDDL", "OSL"] {
            assert!(!list.contains(license), "{license}");
        }
    }

    /// What cargo-about says about crates in `folder`: the name, the
    /// expression and the licenses in use.
    fn said(folder: &Path, crates: &[(&str, &str, &[&str])]) -> Value {
        let package = |name: &str| {
            json!({
                "id": name,
                "name": name,
                "version": "1.0.0",
                "source": "registry",
                "manifest_path": folder.join(name).join("Cargo.toml"),
            })
        };
        let entries = crates
            .iter()
            .map(|(name, offers, _)| json!({ "package": package(name), "license": offers }));
        let licenses = crates.iter().flat_map(|(name, _, used)| {
            used.iter()
                .map(|id| json!({ "id": id, "used_by": [{ "crate": package(name) }] }))
        });
        let mut entries: Vec<Value> = entries.collect();
        entries.push(json!({ "package": { "name": "viareto", "source": null } }));
        json!({ "crates": entries, "licenses": licenses.collect::<Vec<_>>() })
    }

    fn write(folder: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn every_text_is_there_once() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            &[
                ("a/LICENSE-MIT", "MIT, by\nsomebody"),
                ("a/src/license.rs", "code"),
                ("a/engine/COPYING", "ISC, by an engine"),
                ("b/license-mit", "MIT, by somebody\n"),
                ("b/LICENSES/Unicode-3.0.txt", "Unicode"),
            ],
        );
        let said = said(
            folder.path(),
            &[
                (
                    "b",
                    "(MIT OR Zlib) AND Unicode-3.0",
                    &["Unicode-3.0", "MIT"],
                ),
                ("a", "MIT", &["MIT"]),
            ],
        );
        let page = page(&crates(&said, &[]).unwrap());
        for part in [
            "These 2 crates",
            "| a | 1.0.0 | MIT | MIT | [1](#text-1), [2](#text-2) |\n\
             | b | 1.0.0 | (MIT OR Zlib) AND Unicode-3.0 | MIT AND Unicode-3.0 | [1](#text-1), [3](#text-3) |\n",
            "## Text 1\n\nFrom a 1.0.0 `LICENSE-MIT`, b 1.0.0 `license-mit`.\n\n\
             ````text\nMIT, by\nsomebody\n````\n",
            "## Text 2\n\nFrom a 1.0.0 `engine/COPYING`.\n",
        ] {
            assert!(page.contains(part), "{part}\nis not in\n{page}");
        }
        assert!(!page.contains("## Text 4"), "{page}");
        assert!(!page.contains("viareto |"), "{page}");
    }

    #[test]
    fn a_crate_without_a_text_needs_the_one_of_its_project() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            &[
                ("a/COPYRIGHT", "see the license"),
                ("a/engine/LICENSE", "of an engine"),
                ("b/LICENSE", "its own"),
            ],
        );
        let said = said(
            folder.path(),
            &[("a", "MIT", &["MIT"]), ("b", "MIT", &["MIT"])],
        );
        let error = crates(&said, &[]).unwrap_err().to_string();
        assert!(error.ends_with(": a 1.0.0"), "{error}");

        let text = |crates: &[&str]| Upstream {
            file: "licenses/upstream/a.txt".to_owned(),
            text: "MIT, by a".to_owned(),
            crates: crates.iter().map(|name| (*name).to_owned()).collect(),
        };
        let found = crates(&said, &[text(&["a 1.0.0"])]).unwrap();
        assert_eq!(found[0].texts.len(), 3);
        assert!(page(&found).contains("From a 1.0.0.\n\n````text\nMIT, by a\n"));
        // The text of another version may be another one.
        assert!(crates(&said, &[text(&["a 0.9.0"])]).is_err());
        let error = crates(&said, &[text(&["a 1.0.0", "b 1.0.0"])]).unwrap_err();
        assert!(
            error.to_string().contains("nothing needs the text for b"),
            "{error}"
        );
    }
}
