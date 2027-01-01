//! Installs, uses and removes the packages, and writes down what happened: those
//! for Linux in new containers of the distributions, the one for macOS on this
//! machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use serde_json::{Value, json};

use super::{find, folder, hash, macos, name_of, target, windows};
use crate::bundle::OLDEST;
use crate::container::{self, Container, has_failed, said};
use crate::{Options, Result};

/// The same for Windows.
const WINDOWS: [&str; 2] = [".msi", ".zip"];

/// The folder for what explains a failure: a picture of the screen, what the
/// browsers got, and the settings, the history and the messages of Viareto.
const KEPT: &str = "kept";

/// Check both desktop toolkits independently before installing a
/// desktop. On an actual Plasma session install both to test selection.
#[derive(Clone, Copy)]
struct Install {
    image: &'static str,
    end: &'static str,
    session: &'static str,
    shells: &'static str,
}

const fn install(
    image: &'static str,
    end: &'static str,
    session: &'static str,
    shells: &'static str,
) -> Install {
    Install {
        image,
        end,
        session,
        shells,
    }
}

const SYSTEMS: &[Install] = &[
    install("debian:13", ".deb", "x11", "gtk"),
    install("ubuntu:24.04", ".deb", "x11", "gtk"),
    install("ubuntu:26.04", ".deb", "x11", "gtk"),
    install("fedora:45", ".rpm", "x11", "gtk"),
    install("opensuse/tumbleweed", ".rpm", "x11", "gtk"),
    install("ubuntu:24.04", ".tar.gz", "x11", "gtk"),
    install("debian:13", ".deb", "x11", "plasma"),
    install("ubuntu:26.04", ".deb", "x11", "plasma"),
    install("fedora:45", ".rpm", "x11", "plasma"),
    install("opensuse/tumbleweed", ".rpm", "x11", "plasma"),
    install("ubuntu:26.04", ".tar.gz", "x11", "plasma"),
    install("fedora:45", ".rpm", "gnome", "gtk"),
    install("ubuntu:26.04", ".deb", "plasma", "both"),
];

/// A rule for a second browser, and one for a browser that is not there.
const SETTINGS: &str = include_str!("settings.json");

const FILES: [(&str, &str); 3] = [
    ("settings.json", SETTINGS),
    ("verify.sh", include_str!("verify.sh")),
    ("click.sh", include_str!("click.sh")),
];

/// What one container, or this machine, said.
struct Report {
    place: &'static str,
    package: String,
    text: String,
}

pub fn verify(root: &Path, options: &Options) -> Result<()> {
    let target = target(options)?;
    let folder = folder(root, &target);
    let kept = folder.join(KEPT);
    if kept.exists() {
        fs::remove_dir_all(&kept)?;
    }
    let (reports, packages) = if target == macos::TARGET {
        (vec![on_this_mac(&folder)?], vec![find(&folder, ".dmg")?])
    } else if target.contains("-windows-") {
        (
            vec![on_this_pc(root, &folder, &target)?],
            WINDOWS
                .map(|end| find(&folder, end))
                .into_iter()
                .collect::<Result<Vec<_>>>()?,
        )
    } else {
        let files = linux_files(&folder)?;
        (in_containers(&folder, &target, &files)?, files)
    };

    let mut results = Vec::new();
    let mut failures = 0;
    for report in &reports {
        println!("== {} in {}\n{}", report.package, report.place, report.text);
        let result = result(report);
        failures += result["failed"].as_array().map_or(0, Vec::len);
        results.push(result);
    }
    let mut files = Vec::new();
    for package in packages {
        files.push(json!({ "name": name_of(&package)?, "sha256": hash(&package)? }));
    }
    let evidence = json!({ "target": target, "packages": files, "systems": results });
    let file = folder.join(format!("viareto-{target}.evidence.json"));
    fs::write(&file, serde_json::to_string_pretty(&evidence)? + "\n")?;
    println!("{}", file.display());
    if failures > 0 {
        let kept = kept.display();
        return Err(format!("{failures} checks of the packages failed, see {kept}").into());
    }
    Ok(())
}

/// Windows has one list of installed programs for a user, and the check starts
/// the application, so nobody may work on the machine.
fn on_this_pc(root: &Path, folder: &Path, target: &str) -> Result<Report> {
    if !cfg!(windows) {
        return Err("the packages for Windows can only be checked on Windows".into());
    }
    if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
        return Err("the check installs and removes Viareto, and needs VIARETO_TEST_SCREEN".into());
    }
    let package = find(folder, ".msi")?;
    let archive = find(folder, ".zip")?;
    let work = folder.join("checks");
    let older = windows::older(root, target, &archive, &work)?;
    let script = work.join("verify-windows.ps1");
    // Windows PowerShell takes a file without this mark for the old code page.
    let text = format!("\u{feff}{}", include_str!("verify-windows.ps1"));
    fs::write(&script, text)?;
    let settings = work.join("settings.json");
    fs::write(&settings, SETTINGS)?;
    let kept = folder.join(KEPT);
    fs::create_dir_all(&kept)?;
    let output = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Package")
        .arg(&package)
        .arg("-Older")
        .arg(&older)
        .arg("-Archive")
        .arg(&archive)
        .arg("-Registration")
        .arg(root.join(windows::REGISTRATION))
        .args(["-Version", env!("CARGO_PKG_VERSION")])
        .arg("-Settings")
        .arg(&settings)
        .arg("-Kept")
        .arg(&kept)
        // PowerShell 7 puts its own modules here, which this one cannot load.
        .env_remove("PSModulePath")
        .output()?;
    fs::remove_dir_all(&work)?;
    this_machine(&package, said(&output).replace("\r\n", "\n"), &kept)
}

fn this_machine(package: &Path, text: String, kept: &Path) -> Result<Report> {
    if !has_failed(&text) {
        fs::remove_dir_all(kept)?;
    }
    Ok(Report {
        place: "this machine",
        package: name_of(package)?,
        text,
    })
}

/// The checks look into the image. They install it only where
/// `VIARETO_TEST_SCREEN` says that nobody uses the machine.
fn on_this_mac(folder: &Path) -> Result<Report> {
    if !cfg!(target_os = "macos") {
        return Err("the package for macOS can only be checked on macOS".into());
    }
    check_image(folder, &find(folder, ".dmg")?, false)
}

/// A release build verifies the mounted image without installing it. The
/// installation suite writes settings and expects unrestricted custom rules.
pub(super) fn paddle_image(folder: &Path, package: &Path) -> Result<()> {
    let report = check_image(folder, package, true)?;
    println!("{}", report.text);
    if result(&report)["failed"]
        .as_array()
        .is_none_or(|failed| !failed.is_empty())
    {
        return Err("Paddle disk image verification failed".into());
    }
    Ok(())
}

fn check_image(folder: &Path, package: &Path, paddle: bool) -> Result<Report> {
    let script = folder.join("verify-macos.sh");
    fs::write(&script, include_str!("verify-macos.sh"))?;
    let settings = folder.join("verify-settings.json");
    fs::write(&settings, SETTINGS)?;
    let kept = folder.join(KEPT);
    fs::create_dir_all(&kept)?;
    let mut verify = Command::new("/bin/bash");
    verify
        .arg(&script)
        .arg(package)
        .args([env!("CARGO_PKG_VERSION"), OLDEST])
        .arg(&settings)
        .arg(&kept);
    if paddle {
        verify.arg("paddle").env_remove("VIARETO_TEST_SCREEN");
    }
    let output = verify.output();
    fs::remove_file(&script)?;
    fs::remove_file(&settings)?;
    this_machine(package, said(&output?), &kept)
}

/// The two archives each contain their own copy of the public
/// programs. A native install needs the common package as well.
fn components(end: &str, shells: &str) -> &'static [&'static str] {
    match (end, shells) {
        (".tar.gz", "gtk") => &["viareto"],
        (".tar.gz", "plasma") => &["viareto-plasma"],
        (".tar.gz", "both") => &["viareto", "viareto-plasma"],
        (_, "gtk") => &["viareto", "viareto-gtk"],
        (_, "plasma") => &["viareto", "viareto-plasma"],
        (_, "both") => &["viareto", "viareto-gtk", "viareto-plasma"],
        _ => unreachable!(),
    }
}

fn linux_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for end in [".deb", ".rpm", ".tar.gz"] {
        let separator = if end == ".deb" { '_' } else { '-' };
        let mut versions = Vec::new();
        for name in components(end, "both") {
            let prefix = format!("{name}{separator}");
            let package = super::find_version(folder, &prefix, end)?;
            versions.push(name_of(&package)?[prefix.len()..].to_owned());
            files.push(package);
        }
        if versions.iter().any(|name| name != &versions[0]) {
            return Err(format!("different builds of the {end} packages").into());
        }
    }
    Ok(files)
}

impl Install {
    fn packages(self, files: &[PathBuf]) -> Result<Vec<&Path>> {
        let mut packages = Vec::new();
        for name in components(self.end, self.shells) {
            let separator = if self.end == ".deb" { '_' } else { '-' };
            let prefix = format!("{name}{separator}");
            let file = files.iter().find(|file| {
                name_of(file).is_ok_and(|name| super::matches_file(&name, &prefix, self.end))
            });
            packages.push(
                file.ok_or_else(|| format!("no {name} package for {}", self.image))?
                    .as_path(),
            );
        }
        Ok(packages)
    }
}

fn in_containers(folder: &Path, target: &str, files: &[PathBuf]) -> Result<Vec<Report>> {
    let platform = container::platform(target)?;
    let checks = folder.join("checks");
    fs::create_dir_all(&checks)?;
    fs::write(checks.join("plasma.txt"), super::linux::plasma_libraries())?;
    for (name, text) in FILES.into_iter().chain(container::DESKTOP) {
        fs::write(checks.join(name), text)?;
    }
    let kept = folder.join(KEPT);
    let mut reports = Vec::new();
    // Bound the number of simultaneous installs on hosted runners.
    for group in SYSTEMS.chunks(5) {
        thread::scope(|scope| -> Result<()> {
            let runs: Vec<_> = group
                .iter()
                .map(|test| {
                    scope.spawn(|| {
                        inside(*test, platform, &checks, files, &kept)
                            .map_err(|error| error.to_string())
                    })
                })
                .collect();
            for run in runs {
                reports.push(run.join().map_err(|_| "a check ended early")??);
            }
            Ok(())
        })?;
    }
    fs::remove_dir_all(&checks)?;
    Ok(reports)
}

/// Runs the checks in a container of their own.
fn inside(
    test: Install,
    platform: &str,
    checks: &Path,
    files: &[PathBuf],
    kept: &Path,
) -> Result<Report> {
    let Install {
        image,
        end,
        session,
        shells,
    } = test;
    let packages = test.packages(files)?;
    let names = packages
        .iter()
        .map(|p| name_of(p))
        .collect::<Result<Vec<_>>>()?;
    let paths = names
        .iter()
        .map(|name| format!("/checks/{name}"))
        .collect::<Vec<_>>();
    let mut command = vec![
        "/checks/verify.sh",
        env!("CARGO_PKG_VERSION"),
        session,
        shells,
    ];
    command.extend(paths.iter().map(String::as_str));
    let container = Container::new(image, platform, &command)?;
    container.put(checks, "/checks")?;
    for (package, path) in packages.iter().zip(&paths) {
        container.put(package, path)?;
    }
    let text = container.run()?;
    if has_failed(&text) {
        fs::create_dir_all(kept)?;
        let image = image.replace(['/', ':'], "-");
        container.keep(&kept.join(format!("{image}-{session}-{shells}{end}")))?;
    }
    Ok(Report {
        place: image,
        package: names.join(" + "),
        text,
    })
}

fn result(report: &Report) -> Value {
    let after = |word: &str| {
        let lines = report.text.lines();
        let lines = lines.filter_map(|line| line.strip_prefix(word));
        lines.map(str::to_owned).collect::<Vec<_>>()
    };
    let mut failed = after("FAILED ");
    let passed = after("ok ");
    if passed.is_empty() && failed.is_empty() {
        failed.push("the checks said nothing".to_owned());
    }
    json!({
        "place": report.place,
        "system": after("system ").pop(),
        "package": report.package,
        "passed": passed,
        "failed": failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(text: &str) -> Value {
        result(&Report {
            place: "debian:13",
            package: "viareto.deb".to_owned(),
            text: text.to_owned(),
        })
    }

    #[test]
    fn a_report_tells_what_passed_and_what_failed() {
        let value = report("system Debian 13\nok install\nFAILED remove\n    ok why\n");
        assert_eq!(value["system"], "Debian 13");
        assert_eq!(value["passed"], json!(["install"]));
        assert_eq!(value["failed"], json!(["remove"]));
        assert_eq!(report("")["failed"], json!(["the checks said nothing"]));
    }

    fn write_package(folder: &Path, name: &str) -> PathBuf {
        let package = folder.join(name);
        fs::write(&package, name).unwrap();
        let sum = format!("{}  {name}\n", hash(&package).unwrap());
        fs::write(folder.join(format!("{name}.sha256")), sum).unwrap();
        package
    }

    #[test]
    fn every_linux_download_is_used_and_checked() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path();
        for name in [
            "viareto_1_arm64.deb",
            "viareto-gtk_1_arm64.deb",
            "viareto-plasma_1_arm64.deb",
            "viareto-1-1.aarch64.rpm",
            "viareto-gtk-1-1.aarch64.rpm",
            "viareto-plasma-1-1.aarch64.rpm",
            "viareto-1-target.tar.gz",
        ] {
            write_package(folder, name);
        }
        assert!(linux_files(folder).is_err());
        let archive = write_package(folder, "viareto-plasma-1-target.tar.gz");
        let files = linux_files(folder).unwrap();
        assert_eq!(files.len(), 8);
        let mut used = std::collections::BTreeSet::new();
        for install in SYSTEMS {
            let packages = install.packages(&files).unwrap();
            let count = if install.end == ".tar.gz" {
                1
            } else if install.shells == "both" {
                3
            } else {
                2
            };
            assert_eq!(packages.len(), count);
            for package in packages {
                let name = name_of(package).unwrap();
                assert!(name.ends_with(install.end));
                if install.shells == "gtk" {
                    assert!(!name.contains("plasma"));
                }
                if install.shells == "plasma" {
                    assert!(!name.contains("gtk"));
                }
                used.insert(package);
            }
        }
        assert_eq!(used.len(), files.len());
        fs::write(&archive, "changed").unwrap();
        assert!(linux_files(folder).is_err());
        fs::remove_file(archive).unwrap();
        write_package(folder, "viareto-plasma-2-target.tar.gz");
        assert!(linux_files(folder).is_err());
    }

    #[test]
    fn a_changed_package_is_not_checked() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("viareto_1_arm64.deb");
        fs::write(&package, "a").unwrap();
        let sum = format!("{}  viareto_1_arm64.deb\n", hash(&package).unwrap());
        fs::write(folder.path().join("viareto_1_arm64.deb.sha256"), sum).unwrap();
        assert_eq!(find(folder.path(), ".deb").unwrap(), package);
        assert!(find(folder.path(), ".rpm").is_err());
        fs::write(&package, "b").unwrap();
        assert!(find(folder.path(), ".deb").is_err());
    }
}
