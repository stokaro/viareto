//! The packages for users. Linux has two shells, macOS a disk image, and
//! Windows an installer and an archive.

mod linux;
mod macos;
mod msix;
mod store;
mod verify;
mod windows;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::{Options, Result, cargo_command, git, read, run, target_folder};

pub use macos::{paddle, update_feed};
pub use msix::msix;
pub use store::store;
pub use verify::verify;
pub use windows::winget;

/// The public programs on every platform.
const PROGRAMS: [&str; 2] = ["viareto", "viareto-cli"];

/// What a package says about its origin.
#[derive(Clone, Debug)]
struct Build {
    /// The version of the workspace.
    version: String,
    target: String,
    commit: String,
    is_dirty: bool,
    /// The time of the commit, so that two builds of it are alike.
    time: Time,
}

/// One time, written the ways that the packages need. All of them are in UTC.
#[derive(Clone, Debug, Default)]
struct Time {
    seconds: String,
    /// 20261224113045
    digits: String,
    /// 2026-12-24
    day: String,
    /// Thu, 24 Dec 2026 11:30:45 +0000
    mail: String,
    /// Thu Dec 24 2026
    rpm: String,
}

impl Build {
    fn read(root: &Path, target: &str) -> Result<Build> {
        let time = |format: &str| {
            let date = format!("--date=format-local:{format}");
            git(root, &["show", "-s", "--format=%cd", &date, "HEAD"])
        };
        Ok(Build {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            target: target.to_owned(),
            commit: git(root, &["rev-parse", "HEAD"])?,
            is_dirty: !git(root, &["status", "--porcelain"])?.is_empty(),
            time: Time {
                seconds: git(root, &["show", "-s", "--format=%ct", "HEAD"])?,
                digits: time("%Y%m%d%H%M%S")?,
                day: time("%Y-%m-%d")?,
                mail: time("%a, %d %b %Y %H:%M:%S +0000")?,
                rpm: time("%a %b %d %Y")?,
            },
        })
    }

    /// The version for a package manager. A build before the release comes
    /// before it, and a later commit after an earlier one.
    fn package_version(&self) -> String {
        let Some((number, before)) = self.version.split_once('-') else {
            return self.version.clone();
        };
        let commit = self.commit.get(..7).unwrap_or(&self.commit);
        let dirty = if self.is_dirty { ".dirty" } else { "" };
        let time = &self.time.digits;
        format!("{number}~{before}+{time}.{commit}{dirty}")
    }

    /// The same for the name of a file that no package manager reads. "~" is a
    /// character that some programs do not take in a path.
    fn file_version(&self) -> String {
        self.package_version().replace('~', "-")
    }

    fn info(&self) -> Result<String> {
        let info = json!({
            "name": "viareto",
            "version": self.version,
            "target": self.target,
            "commit": self.commit,
            "dirty": self.is_dirty,
        });
        Ok(serde_json::to_string_pretty(&info)? + "\n")
    }
}

/// The target of this machine, unless another one was named. The package for
/// macOS is for both architectures.
fn target(options: &Options) -> Result<String> {
    let target = if let Some(target) = &options.target {
        target.clone()
    } else {
        let about = read(Command::new("rustc").arg("-vV"))?;
        let host = about.lines().find_map(|line| line.strip_prefix("host: "));
        host.ok_or("rustc names no host")?.to_owned()
    };
    Ok(if target.ends_with("-apple-darwin") {
        macos::TARGET.to_owned()
    } else {
        target
    })
}

/// The packages of one target are in a folder of their own.
fn folder(root: &Path, target: &str) -> PathBuf {
    target_folder(root).join("package").join(target)
}

pub fn package(root: &Path, options: &Options) -> Result<()> {
    let target = target(options)?;
    let is_windows = target.ends_with("-pc-windows-msvc");
    let is_here = (cfg!(target_os = "linux") && target.contains("-linux-"))
        || (cfg!(target_os = "macos") && target == macos::TARGET)
        || (cfg!(windows) && is_windows);
    if !is_here {
        return Err(format!("the packages for {target} cannot be made on this system").into());
    }
    let build = Build::read(root, &target)?;
    let folder = prepare(root, &target)?;
    let packages = if target == macos::TARGET {
        macos::packages(root, &build, &folder)?
    } else if is_windows {
        windows::packages(root, &build, &folder)?
    } else {
        linux::packages(root, &build, &folder)?
    };
    for package in packages {
        record(&folder, &package)?;
    }
    Ok(())
}

fn prepare(root: &Path, target: &str) -> Result<PathBuf> {
    let folder = folder(root, target);
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

fn record(folder: &Path, package: &Path) -> Result<()> {
    let name = name_of(package)?;
    let sum = format!("{}  {name}\n", hash(package)?);
    fs::write(folder.join(format!("{name}.sha256")), sum)?;
    println!("{}", package.display());
    Ok(())
}

/// Builds the two programs for a target, and says in which folder they are.
fn programs(root: &Path, target: &str, variables: &[(&str, &str)]) -> Result<PathBuf> {
    let mut command = cargo_command();
    command
        .args(["build", "--locked", "--release", "--target", target])
        .args(["-p", "viareto", "-p", "viareto-cli"])
        .envs(variables.iter().copied());
    run(root, &mut command)?;
    Ok(target_folder(root).join(target).join("release"))
}

/// The licenses of Viareto, and of what a package contains. `belongs` says
/// which files of `licenses/` are about it.
fn notices(root: &Path, to: &Path, belongs: fn(&str) -> bool) -> Result<()> {
    for name in ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"] {
        put(&to.join(name), &fs::read(root.join(name))?, false)?;
    }
    for file in fs::read_dir(root.join("licenses"))? {
        let file = file?.path();
        let name = name_of(&file)?;
        if belongs(&name) {
            put(&to.join("licenses").join(name), &fs::read(&file)?, false)?;
        }
    }
    Ok(())
}

/// Writes a file with the rights that a package needs, whatever the user's
/// own ones are.
fn put(file: &Path, content: &[u8], is_program: bool) -> Result<()> {
    let folder = file.parent().ok_or("a file needs a folder")?;
    fs::create_dir_all(folder)?;
    fs::write(file, content)?;
    if cfg!(windows) {
        return Ok(());
    }
    let mode = if is_program { "755" } else { "644" };
    let status = Command::new("chmod").arg(mode).arg(file).status()?;
    if !status.success() {
        return Err(format!("chmod failed for {}", file.display()).into());
    }
    Ok(())
}

/// The files below a folder, in their order, with paths from there.
fn files(folder: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_owned()];
    while let Some(next) = open.pop() {
        for entry in fs::read_dir(&next)? {
            let path = entry?.path();
            if path.is_dir() {
                open.push(path);
            } else {
                let path = path.strip_prefix(folder)?;
                let path = path.to_str().ok_or("a path is not UTF-8")?;
                found.push(path.to_owned());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The one package of a kind, with the hash that its file beside it says.
fn find(folder: &Path, end: &str) -> Result<PathBuf> {
    find_version(folder, "", end)
}

/// Keep the public program's RPM and archive distinct from a
/// shell's. A version always starts with a digit.
fn matches_file(name: &str, prefix: &str, end: &str) -> bool {
    name.ends_with(end)
        && (prefix.is_empty()
            || name
                .strip_prefix(prefix)
                .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit())))
}

fn find_version(folder: &Path, prefix: &str, end: &str) -> Result<PathBuf> {
    let mut found = Vec::new();
    let entries = fs::read_dir(folder)
        .map_err(|error| format!("{}: {error}; run cargo xtask package", folder.display()))?;
    for entry in entries {
        let path = entry?.path();
        if matches_file(&name_of(&path)?, prefix, end) {
            found.push(path);
        }
    }
    let [package] = found.as_slice() else {
        return Err(format!(
            "{} has {} packages {prefix}*{end}",
            folder.display(),
            found.len()
        )
        .into());
    };
    let name = name_of(package)?;
    let said = fs::read_to_string(folder.join(format!("{name}.sha256")))?;
    if said != format!("{}  {name}\n", hash(package)?) {
        return Err(format!("{name} is not the file that its hash was made of").into());
    }
    Ok(package.clone())
}

fn name_of(file: &Path) -> Result<String> {
    let name = file.file_name().and_then(|name| name.to_str());
    Ok(name.ok_or("a file has no name")?.to_owned())
}

pub fn hash(file: &Path) -> Result<String> {
    let hash = Sha256::digest(fs::read(file)?);
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The licenses of everything that is linked into the programs, as one SPDX
/// expression.
fn licenses(root: &Path, target: &str) -> Result<String> {
    let crates = read(
        cargo_command()
            .current_dir(root)
            .args(["tree", "--locked", "--prefix", "none", "--format", "{p}"])
            .args(["--edges", "normal", "--target", target])
            .args(["-p", "viareto", "-p", "viareto-cli"]),
    )?;
    let list = fs::read_to_string(root.join("licenses/dependencies.md"))?;
    expression(&crates, &list)
}

/// `crates` has one crate per line, as in `serde v1.0.0 (proc-macro)`. `list`
/// is the generated list of licenses.
fn expression(crates: &str, list: &str) -> Result<String> {
    let mut used = std::collections::BTreeSet::new();
    for line in crates.lines().filter(|line| !line.is_empty()) {
        let mut words = line.split(' ');
        let (Some(name), Some(version)) = (words.next(), words.next()) else {
            return Err(format!("cargo tree says {line:?}").into());
        };
        if name.starts_with("viareto") {
            continue;
        }
        let row = format!("| {name} | {} |", version.trim_start_matches('v'));
        let license = list
            .lines()
            .find(|line| line.starts_with(&row))
            .and_then(|line| line.split(" | ").nth(3))
            .ok_or_else(|| format!("licenses/dependencies.md has no {name} {version}"))?;
        used.extend(license.split(" AND ").map(str::to_owned));
    }
    used.remove("MIT");
    let others: String = used.iter().map(|one| format!(" AND {one}")).collect();
    Ok(format!("MIT{others}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn build(version: &str) -> Build {
        Build {
            version: version.to_owned(),
            target: "aarch64-unknown-linux-gnu".to_owned(),
            commit: "0123456789abcdef".to_owned(),
            is_dirty: false,
            time: Time {
                seconds: "1798111845".to_owned(),
                digits: "20261224113045".to_owned(),
                day: "2026-12-24".to_owned(),
                mail: "Thu, 24 Dec 2026 11:30:45 +0000".to_owned(),
                rpm: "Thu Dec 24 2026".to_owned(),
            },
        }
    }

    #[test]
    fn a_version_before_the_release_is_a_lower_one() {
        assert_eq!(build("1.2.3").package_version(), "1.2.3");
        let mut early = build("1.2.3-dev");
        assert_eq!(early.package_version(), "1.2.3~dev+20261224113045.0123456");
        early.is_dirty = true;
        assert!(early.package_version().ends_with(".0123456.dirty"));
    }

    #[test]
    fn the_licenses_are_those_of_the_crates_in_the_programs() {
        let list = "| a | 1.0.0 | MIT OR Apache-2.0 | MIT | [1](#text-1) |\n\
                    | b | 2.0.0 | Zlib AND ISC | ISC AND Zlib | [2](#text-2) |\n\
                    | c | 3.0.0 | BSD-3-Clause | BSD-3-Clause | [3](#text-3) |\n";
        let crates = "viareto v0.1.0-dev (/work/apps/viareto)\na v1.0.0\nb v2.0.0 (proc-macro)\n\n\
                      viareto-cli v0.1.0-dev (/work/apps/viareto-cli)\na v1.0.0 (*)\n";
        assert_eq!(expression(crates, list).unwrap(), "MIT AND ISC AND Zlib");
        assert!(expression("d v1.0.0\n", list).is_err());
        assert!(expression("a v1.0.1\n", list).is_err());
    }
}
