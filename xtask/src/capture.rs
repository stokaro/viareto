//! Pictures of the windows as each system draws them, with a list that says
//! where they come from. The tests of the shells take them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::container::{self, Container, has_failed};
use crate::runtime::{fetch, unpack};
use crate::{Result, cargo_command, git, package, read, target_folder};

/// The desktops for Linux, the name of each in a picture, and where it runs.
const DESKTOPS: [(&str, &str, &str); 2] = [
    ("gnome", "linux-gnome", "fedora:45"),
    ("plasma", "linux-kde", "ubuntu:26.04"),
];
const SCRIPT: (&str, &str) = ("capture.sh", include_str!("package/capture.sh"));

/// It looks at the windows on Windows as a program for people with
/// disabilities does.
const AXE: &str = "2.4.2";
const AXE_SHA256: &str = "aeca43f41c89b3ffb1db84011539e609ecd7cb3badd6e78fada2ada327d10a64";
/// The start of a line in what the tests say.
const FOUND: &str = "Axe.Windows, ";

/// The pictures of one system.
struct Taken {
    /// Goes into the name of the list.
    name: String,
    system: String,
    desktop: Option<String>,
    /// What the tests said, with the file of each picture on a line.
    said: String,
}

pub fn capture(root: &Path) -> Result<()> {
    let folder = target_folder(root).join("gui-capture");
    fs::create_dir_all(&folder)?;
    let taken = if cfg!(target_os = "macos") {
        vec![on_macos(root, &folder)?]
    } else if cfg!(windows) {
        vec![on_windows(root, &folder)?]
    } else {
        on_linux(root, &folder)?
    };
    let origin = json!({
        "revision": git(root, &["rev-parse", "HEAD"])?,
        "dirty": !git(root, &["status", "--porcelain"])?.is_empty(),
    });
    let mut found = Vec::new();
    for taken in taken {
        let lines = taken.said.lines().filter(|line| line.starts_with(FOUND));
        found.extend(lines.map(str::to_owned));
        let list = list(&taken, &origin, &folder)?;
        let count = list["pictures"].as_array().map_or(0, Vec::len);
        let file = folder.join(format!("{}.json", taken.name));
        fs::write(&file, serde_json::to_string_pretty(&list)? + "\n")?;
        println!("{}: {count} pictures, {}", taken.system, file.display());
    }
    match found.is_empty() {
        true => Ok(()),
        false => Err(found.join("\n").into()),
    }
}

fn is_for_tests() -> bool {
    std::env::var_os("VIARETO_TEST_SCREEN").is_some()
}

/// Runs the test of a shell that takes pictures, and returns what it prints.
fn test(root: &Path, package: &str, name: &str, arguments: &[&str]) -> Result<String> {
    read(&mut test_command(root, package, name, arguments))
}

fn test_command(root: &Path, package: &str, name: &str, arguments: &[&str]) -> Command {
    let mut command = cargo_command();
    command
        .current_dir(root)
        .args(["test", "--locked", "--all-features", "--package", package])
        .args(["--test", name, "--"])
        .args(arguments)
        .stderr(Stdio::inherit());
    command
}

/// Brings Axe.Windows. Nothing of it goes into Viareto.
fn axe(root: &Path) -> Result<PathBuf> {
    let folder = target_folder(root).join("axe-windows").join(AXE);
    let program = folder.join("AxeWindowsCLI.exe");
    if program.is_file() {
        return Ok(program);
    }
    // The name appears only when everything is there.
    let work = folder.with_extension("new");
    for old in [&work, &folder] {
        if old.exists() {
            fs::remove_dir_all(old)?;
        }
    }
    fs::create_dir_all(&work)?;
    let archive = work.join("axe.zip");
    let link = format!(
        "https://github.com/microsoft/axe-windows/releases/download/v{AXE}/AxeWindowsCLI-{AXE}.zip"
    );
    fetch(root, &link, AXE_SHA256, &archive)?;
    unpack(root, &archive, &work, &[])?;
    fs::remove_file(&archive)?;
    fs::rename(&work, &folder)?;
    Ok(program)
}

/// The windows are photographed where the user does not see them. Only the menu
/// needs a screen that nobody uses.
fn on_macos(root: &Path, folder: &Path) -> Result<Taken> {
    let to = folder.display().to_string();
    let mut said = test(root, "viareto", "windows", &["pictures", &to])?;
    said += "\n";
    said += &test(root, "viareto-platform-macos", "shell", &["pictures", &to])?;
    if is_for_tests() {
        let dark = read(Command::new("defaults").args(["read", "-g", "AppleInterfaceStyle"]));
        let look = if dark.is_ok() { "dark" } else { "light" };
        let menu = folder.join(format!("menu/macos-menu-{look}.png"));
        let menu = menu.display().to_string();
        test(root, "viareto", "windows", &["menu", &menu])?;
        said += &format!("\n{menu}");
        // Register a copy only on the disposable macOS runner. The system
        // builds the Services menu from the installed bundle and a selection.
        if std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted")
            && std::env::var("RUNNER_OS").as_deref() == Ok("macOS")
        {
            crate::bundle::bundle(
                root,
                &crate::Options::default(),
                crate::bundle::Edition::Standard,
            )?;
            let services = read(
                Command::new("/bin/bash")
                    .current_dir(root)
                    .arg("xtask/src/check-apple-strings.sh")
                    .arg(target_folder(root).join("bundle/Viareto.app"))
                    .arg(folder.join("translation")),
            )?;
            check_services(&services)?;
            said += "\n";
            said += &services;
        }
    }
    let version = read(Command::new("sw_vers").arg("-productVersion"))?;
    Ok(Taken {
        name: "macos".to_owned(),
        system: format!("macOS {version}"),
        desktop: None,
        said,
    })
}

/// The client can write the pictures and still leave them out of the
/// manifest if the launcher keeps its output in a log.
fn check_services(report: &str) -> Result<()> {
    let files = pictures(report);
    for language in ["en", "ru"] {
        for look in ["light", "dark"] {
            let name = format!("translation/macos-services-{language}-{look}.png");
            let expected = Path::new(&name);
            let count = files
                .iter()
                .filter(|file| file.as_path() == expected)
                .count();
            if count != 1 {
                return Err(format!("expected one Services picture named {name}").into());
            }
        }
    }
    Ok(())
}

/// The windows have the colors that the user chose for the apps of Windows.
fn on_windows(root: &Path, folder: &Path) -> Result<Taken> {
    if !is_for_tests() {
        return Err(
            "the pictures need the screen and the keyboard, and VIARETO_TEST_SCREEN".into(),
        );
    }
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = read(Command::new("reg").args(["query", key, "/v", "AppsUseLightTheme"]));
    let is_dark = light.is_ok_and(|value| value.ends_with("0x0"));
    let look = if is_dark { "dark" } else { "light" };
    let to = folder.display().to_string();
    let arguments = ["pictures", &to, look];
    let tool = axe(root)?;
    let mut said = String::new();
    for (package, test) in [
        ("viareto-platform-windows", "shell"),
        ("viareto", "windows"),
    ] {
        let mut command = test_command(root, package, test, &arguments);
        command.env("VIARETO_AXE", &tool);
        said.push_str(&read(&mut command)?);
        said.push('\n');
    }
    Ok(Taken {
        name: format!("windows-{look}"),
        system: read(Command::new("cmd").args(["/c", "ver"]))?
            .trim()
            .to_owned(),
        desktop: None,
        said,
    })
}

/// A desktop of its own draws the windows, with its panel around them.
fn on_linux(root: &Path, folder: &Path) -> Result<Vec<Taken>> {
    let platform = container::platform(std::env::consts::ARCH)?;
    let checks = folder.join("checks");
    fs::create_dir_all(&checks)?;
    for (name, text) in [SCRIPT].into_iter().chain(container::DESKTOP) {
        fs::write(checks.join(name), text)?;
    }
    fs::copy(
        program(root, "viareto-platform-linux", "shell", &["--all-features"])?,
        checks.join("pictures"),
    )?;
    fs::copy(
        program(root, "viareto", "windows", &["--features", "probe"])?,
        checks.join("translated"),
    )?;
    let mut all = Vec::new();
    for (desktop, name, image) in DESKTOPS {
        if desktop == "plasma" {
            fs::copy(
                program(root, "viareto-platform-kde", "shell", &["--all-features"])?,
                checks.join("kirigami"),
            )?;
            fs::copy(
                program(
                    root,
                    "viareto",
                    "windows",
                    &["--no-default-features", "--features", "plasma,probe"],
                )?,
                checks.join("qt-translated"),
            )?;
            let clicks = build_test(
                root,
                "viareto",
                "click",
                &["--no-default-features", "--features", "plasma"],
            )?;
            fs::copy(executable(&clicks, "click")?, checks.join("qt-click"))?;
            fs::copy(executable(&clicks, "viareto")?, checks.join("viareto"))?;
        }
        let command = ["/checks/capture.sh", desktop, name];
        let container = Container::new(image, platform, &command)?;
        container.put(&checks, "/checks")?;
        let said = container.run()?;
        let kept = folder.join(format!("{name}-kept"));
        if kept.exists() {
            fs::remove_dir_all(&kept)?;
        }
        container.keep(&kept)?;
        if has_failed(&said) {
            return Err(format!("{said}\nsee {}", kept.display()).into());
        }
        for picture in pictures(&said) {
            let to = folder.join(&picture);
            fs::create_dir_all(to.parent().ok_or("a picture has no folder")?)?;
            fs::copy(kept.join("pictures").join(&picture), to)?;
        }
        fs::remove_dir_all(&kept)?;
        let after = |word: &str| {
            let mut lines = said.lines();
            lines.find_map(|line| line.strip_prefix(word).map(str::to_owned))
        };
        all.push(Taken {
            name: name.to_owned(),
            system: after("system ").ok_or("the container does not say what it is")?,
            desktop: after("desktop "),
            said,
        });
    }
    fs::remove_dir_all(&checks)?;
    Ok(all)
}

/// Builds the test that takes pictures on Linux and returns where it is.
fn program(root: &Path, package: &str, test: &str, features: &[&str]) -> Result<PathBuf> {
    executable(&build_test(root, package, test, features)?, test)
}

fn build_test(root: &Path, package: &str, test: &str, features: &[&str]) -> Result<String> {
    read(
        cargo_command()
            .current_dir(root)
            .args(["test", "--locked", "--no-run"])
            .args(features)
            .args(["--package", package, "--test", test])
            .args(["--message-format", "json-render-diagnostics"])
            .stderr(Stdio::inherit()),
    )
}

/// The click test needs the desktop program from this same build.
fn executable(messages: &str, target: &str) -> Result<PathBuf> {
    let mut programs = messages.lines().filter_map(|line| {
        let message: Value = serde_json::from_str(line).ok()?;
        let program = message["executable"].as_str()?;
        (message["target"]["name"] == target).then(|| PathBuf::from(program))
    });
    Ok(programs
        .next_back()
        .ok_or_else(|| format!("cargo names no executable for {target}"))?)
}

/// The pictures that a test names, each below the folder of its topic.
fn pictures(said: &str) -> Vec<PathBuf> {
    let lines = said.lines().map(|line| line.trim_end().replace('\\', "/"));
    let files = lines.filter(|line| line.ends_with(".png"));
    let files = files.filter_map(|file| {
        let mut parts = file.rsplitn(3, '/');
        let (name, topic) = (parts.next()?, parts.next()?);
        Some(Path::new(topic).join(name))
    });
    files.collect()
}

fn list(taken: &Taken, origin: &Value, folder: &Path) -> Result<Value> {
    let mut scale = None;
    for line in taken.said.lines() {
        if let Some(number) = line.strip_prefix("scale ") {
            scale = Some(number.trim().parse::<f64>()?);
        }
    }
    let mut entries = Vec::new();
    for picture in pictures(&taken.said) {
        let file = folder.join(&picture);
        let [width, height] =
            size(&fs::read(&file)?).ok_or_else(|| format!("{} is no picture", file.display()))?;
        let name = picture.with_extension("");
        let name = name.to_string_lossy();
        let mut looks = ["light", "dark"].into_iter();
        let look = looks.find(|look| name.ends_with(look));
        entries.push(json!({
            "file": picture.to_string_lossy().replace('\\', "/"),
            "look": look,
            "width": width,
            "height": height,
            "sha256": package::hash(&file)?,
        }));
    }
    if entries.is_empty() {
        return Err(format!("{} has no pictures", taken.system).into());
    }
    Ok(json!({
        "system": taken.system,
        "desktop": taken.desktop,
        "architecture": std::env::consts::ARCH,
        "scale": scale,
        "origin": origin,
        "pictures": entries,
    }))
}

/// The width and the height of a PNG file, which its first part has.
fn size(content: &[u8]) -> Option<[u32; 2]> {
    let rest = content.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let number = |at: usize| Some(u32::from_be_bytes(rest.get(at..at + 4)?.try_into().ok()?));
    (rest.get(4..8)? == b"IHDR").then_some(())?;
    Some([number(8)?, number(12)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_click_test_and_its_desktop_program_come_from_one_build() {
        let messages = r#"{"target":{"name":"viareto"},"executable":null}
{"target":{"name":"click"},"executable":"tests/click-01"}
{"target":{"name":"viareto"},"executable":"debug/viareto"}
{"target":{"name":"click"},"executable":null}"#;
        assert_eq!(
            executable(messages, "click").unwrap(),
            Path::new("tests/click-01")
        );
        assert_eq!(
            executable(messages, "viareto").unwrap(),
            Path::new("debug/viareto")
        );
        assert!(executable(messages, "absent").is_err());
    }

    #[test]
    fn the_services_launcher_reports_each_picture_once() {
        let report = "/tmp/translation/macos-services-en-dark.png\n\
                      /tmp/translation/macos-services-en-light.png\n\
                      /tmp/translation/macos-services-ru-dark.png\n\
                      /tmp/translation/macos-services-ru-light.png\n";
        check_services(report).unwrap();
        assert!(check_services("").is_err());
        assert!(check_services(&report.replace("ru-dark", "en-dark")).is_err());
        assert!(check_services(&report.repeat(2)).is_err());
    }

    #[test]
    fn a_picture_is_named_below_its_topic() {
        let said = "scale 2\nC:\\work\\gui-capture\\menu\\windows-light.png\r\n\
                    /kept/pictures/settings/linux-kde-general-dark.png\nshared: []\n";
        let wanted = [
            "menu/windows-light.png",
            "settings/linux-kde-general-dark.png",
        ];
        assert_eq!(pictures(said), wanted.map(PathBuf::from));
    }

    #[test]
    fn the_list_says_where_a_picture_comes_from() {
        let folder = tempfile::tempdir().unwrap();
        let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        picture.extend([0, 0, 1, 2, 0, 0, 0, 9]);
        fs::create_dir(folder.path().join("menu")).unwrap();
        fs::write(folder.path().join("menu/macos-dark.png"), picture).unwrap();
        let mut taken = Taken {
            name: "macos".to_owned(),
            system: "macOS 15.8.3".to_owned(),
            desktop: None,
            said: "/x/menu/macos-dark.png\nscale 1.5".to_owned(),
        };
        let origin = json!({ "revision": "abc", "dirty": false });
        let written = list(&taken, &origin, folder.path()).unwrap();
        assert_eq!(written["scale"], 1.5);
        assert_eq!(written["origin"], origin);
        let entry = &written["pictures"][0];
        assert_eq!(
            (&entry["width"], &entry["height"]),
            (&json!(258), &json!(9))
        );
        assert_eq!(entry["look"], "dark");
        taken.said = String::new();
        assert!(list(&taken, &origin, folder.path()).is_err());
    }
}
