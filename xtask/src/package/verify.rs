//! Installs, uses and removes the packages, and writes down what happened: those
//! for Linux in new containers of the distributions, the one for macOS on this
//! machine.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::{Value, json};

use super::{find, folder, hash, macos, name_of, read, target, windows};
use crate::bundle::OLDEST;
use crate::{Options, Result};

/// The ends of the names of the packages for Linux.
const LINUX: [&str; 3] = [".deb", ".rpm", ".tar.gz"];
/// The same for Windows.
const WINDOWS: [&str; 2] = [".msi", ".zip"];

/// The folder for what explains a failure: a picture of the screen, what the
/// browsers got, and the settings, the history and the messages of Viareto.
const KEPT: &str = "kept";

/// The images, the end of the name of the package for each, and the session
/// that links are opened in.
const SYSTEMS: [(&str, &str, &str); 8] = [
    ("debian:13", ".deb", "x11"),
    ("ubuntu:24.04", ".deb", "x11"),
    ("ubuntu:26.04", ".deb", "x11"),
    ("fedora:45", ".rpm", "x11"),
    ("opensuse/tumbleweed", ".rpm", "x11"),
    ("ubuntu:24.04", ".tar.gz", "x11"),
    ("fedora:45", ".rpm", "gnome"),
    ("fedora:45", ".rpm", "plasma"),
];

/// A rule for a second browser, and one for a browser that is not there.
const SETTINGS: &str = include_str!("settings.json");

const FILES: [(&str, &str); 4] = [
    ("settings.json", SETTINGS),
    ("session.sh", include_str!("session.sh")),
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
    let (reports, ends) = if target == macos::TARGET {
        (vec![on_this_mac(&folder)?], &[".dmg"][..])
    } else if target.contains("-windows-") {
        (vec![on_this_pc(root, &folder, &target)?], &WINDOWS[..])
    } else {
        (in_containers(&folder, &target)?, &LINUX[..])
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
    for end in ends {
        let package = find(&folder, end)?;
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
    let package = find(folder, ".dmg")?;
    let script = folder.join("verify-macos.sh");
    fs::write(&script, include_str!("verify-macos.sh"))?;
    let settings = folder.join("verify-settings.json");
    fs::write(&settings, SETTINGS)?;
    let kept = folder.join(KEPT);
    fs::create_dir_all(&kept)?;
    let output = Command::new("/bin/bash")
        .arg(&script)
        .arg(&package)
        .args([env!("CARGO_PKG_VERSION"), OLDEST])
        .arg(&settings)
        .arg(&kept)
        .output();
    fs::remove_file(&script)?;
    fs::remove_file(&settings)?;
    this_machine(&package, said(&output?), &kept)
}

/// `docker` follows its own settings, such as `DOCKER_CONTEXT`. The files are
/// copied, so the containers can be on another machine.
fn in_containers(folder: &Path, target: &str) -> Result<Vec<Report>> {
    let platform = match target.split('-').next() {
        Some("x86_64") => "linux/amd64",
        Some("aarch64") => "linux/arm64",
        _ => return Err(format!("{target} has no containers").into()),
    };
    let mut packages = Vec::new();
    for (image, end, session) in SYSTEMS {
        packages.push((image, session, find(folder, end)?));
    }
    let checks = folder.join("checks");
    fs::create_dir_all(&checks)?;
    for (name, text) in FILES {
        fs::write(checks.join(name), text)?;
    }
    let runs: Vec<_> = packages
        .into_iter()
        .map(|(image, session, package)| {
            let checks = checks.clone();
            let kept = folder.join(KEPT);
            thread::spawn(move || {
                let report = inside(image, session, platform, &checks, &package, &kept);
                report.map_err(|error| error.to_string())
            })
        })
        .collect();
    let mut reports = Vec::new();
    for run in runs {
        reports.push(run.join().map_err(|_| "a check ended early")??);
    }
    fs::remove_dir_all(&checks)?;
    Ok(reports)
}

/// Runs the checks in a container of their own, which goes away afterward.
fn inside(
    image: &'static str,
    session: &str,
    platform: &str,
    checks: &Path,
    package: &Path,
    kept: &Path,
) -> Result<Report> {
    let name = name_of(package)?;
    let container = read(
        Command::new("docker")
            .args(["create", "--quiet", "--platform", platform, image])
            .args(["sh", "/checks/verify.sh"])
            .arg(format!("/checks/{name}"))
            .args([env!("CARGO_PKG_VERSION"), session]),
    )?;
    let text = fill_and_run(&container, checks, package, &name);
    if text.as_ref().is_ok_and(|text| has_failed(text)) {
        let end = package.extension().unwrap_or_default().display();
        let name = format!("{}-{session}-{end}", image.replace(['/', ':'], "-"));
        fs::create_dir_all(kept)?;
        let _ = Command::new("docker")
            .args(["cp", "--quiet", &format!("{container}:/kept")])
            .arg(kept.join(name))
            .status();
    }
    let _ = Command::new("docker")
        .args(["rm", "--force", "--volumes", &container])
        .stdout(Stdio::null())
        .status();
    Ok(Report {
        place: image,
        package: name,
        text: text?,
    })
}

fn fill_and_run(container: &str, checks: &Path, package: &Path, name: &str) -> Result<String> {
    for (from, to) in [(checks, "/checks"), (package, &*format!("/checks/{name}"))] {
        read(
            Command::new("docker")
                .arg("cp")
                .arg(from)
                .arg(format!("{container}:{to}")),
        )?;
    }
    let output = Command::new("docker")
        .args(["start", "--attach", container])
        .output()?;
    Ok(said(&output))
}

/// The lines of the checks, and one more when they did not come to the end.
fn said(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        text.push_str(&format!(
            "FAILED to the end, {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    text
}

fn has_failed(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("FAILED "))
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
