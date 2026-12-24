//! Installs and removes the packages in new containers of the distributions,
//! and writes down what happened.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use serde_json::{Value, json};

use super::{folder, hash, name_of, read, target};
use crate::{Options, Result};

/// The images, and the end of the name of the package for each.
const SYSTEMS: [(&str, &str); 6] = [
    ("debian:13", ".deb"),
    ("ubuntu:24.04", ".deb"),
    ("ubuntu:26.04", ".deb"),
    ("fedora:45", ".rpm"),
    ("opensuse/tumbleweed", ".rpm"),
    ("ubuntu:24.04", ".tar.gz"),
];

const FILES: [(&str, &str); 2] = [
    ("verify.sh", include_str!("verify.sh")),
    ("click.sh", include_str!("click.sh")),
];

/// What one container said.
struct Report {
    image: &'static str,
    package: String,
    text: String,
}

/// `docker` follows its own settings, such as `DOCKER_CONTEXT`. The files are
/// copied, so the containers can be on another machine.
pub fn verify(root: &Path, options: &Options) -> Result<()> {
    let target = target(options)?;
    let folder = folder(root, &target);
    let platform = match target.split('-').next() {
        Some("x86_64") => "linux/amd64",
        Some("aarch64") => "linux/arm64",
        _ => return Err(format!("{target} has no containers").into()),
    };
    let mut packages = Vec::new();
    for (image, end) in SYSTEMS {
        packages.push((image, find(&folder, end)?));
    }
    let checks = folder.join("checks");
    fs::create_dir_all(&checks)?;
    for (name, text) in FILES {
        fs::write(checks.join(name), text)?;
    }
    let runs: Vec<_> = packages
        .into_iter()
        .map(|(image, package)| {
            let checks = checks.clone();
            thread::spawn(move || {
                inside(image, platform, &checks, &package).map_err(|error| error.to_string())
            })
        })
        .collect();
    let mut reports = Vec::new();
    for run in runs {
        reports.push(run.join().map_err(|_| "a check ended early")??);
    }
    fs::remove_dir_all(&checks)?;

    let mut results = Vec::new();
    let mut failures = 0;
    for report in &reports {
        println!("== {} in {}\n{}", report.package, report.image, report.text);
        let result = result(report);
        failures += result["failed"].as_array().map_or(0, Vec::len);
        results.push(result);
    }
    let mut files = Vec::new();
    for end in [".deb", ".rpm", ".tar.gz"] {
        let package = find(&folder, end)?;
        files.push(json!({ "name": name_of(&package)?, "sha256": hash(&package)? }));
    }
    let evidence = json!({ "target": target, "packages": files, "systems": results });
    let file = folder.join(format!("viareto-{target}.evidence.json"));
    fs::write(&file, serde_json::to_string_pretty(&evidence)? + "\n")?;
    println!("{}", file.display());
    if failures > 0 {
        return Err(format!("{failures} checks of the packages failed").into());
    }
    Ok(())
}

/// The one package of a kind, with the hash that its file beside it says.
fn find(folder: &Path, end: &str) -> Result<PathBuf> {
    let mut found = Vec::new();
    let entries = fs::read_dir(folder)
        .map_err(|error| format!("{}: {error}; run cargo xtask package", folder.display()))?;
    for entry in entries {
        let path = entry?.path();
        if name_of(&path)?.ends_with(end) {
            found.push(path);
        }
    }
    let [package] = found.as_slice() else {
        return Err(format!("{} has {} packages *{end}", folder.display(), found.len()).into());
    };
    let name = name_of(package)?;
    let said = fs::read_to_string(folder.join(format!("{name}.sha256")))?;
    if said != format!("{}  {name}\n", hash(package)?) {
        return Err(format!("{name} is not the file that its hash was made of").into());
    }
    Ok(package.clone())
}

/// Runs the checks in a container of their own, which goes away afterward.
fn inside(image: &'static str, platform: &str, checks: &Path, package: &Path) -> Result<Report> {
    let name = name_of(package)?;
    let container = read(
        Command::new("docker")
            .args(["create", "--quiet", "--platform", platform, image])
            .args(["sh", "/checks/verify.sh"])
            .arg(format!("/checks/{name}"))
            .arg(env!("CARGO_PKG_VERSION")),
    )?;
    let text = fill_and_run(&container, checks, package, &name);
    let _ = Command::new("docker")
        .args(["rm", "--force", "--volumes", &container])
        .stdout(Stdio::null())
        .status();
    Ok(Report {
        image,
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
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        text.push_str(&format!(
            "FAILED to the end, {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(text)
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
        "image": report.image,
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
            image: "debian:13",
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
