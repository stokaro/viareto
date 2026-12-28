//! The packages for Linux: deb, rpm, and an archive for everything else.
//!
//! The tools of the distributions make them, so that the names of the
//! libraries that a program needs come from the distributions as well.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Build, PROGRAMS, files, licenses, notices, put, read};
use crate::{Result, cargo_command, run, target_folder};

const ID: &str = "com.stokaro.viareto";
/// The files that Viareto writes itself when no package did.
const SHARED: &str = "crates/system/linux";
/// Where KDE looks for the programs of its share menu.
const SHARE_MENU: &str = "usr/share/kpackage/Purpose";
const OWN: &str = "release/linux";
const SYMBOL: &str = "shared/linux/icons/com.stokaro.viareto.outline-symbolic.svg";
/// No mail arrives there. The packages name the page for problems.
const MAINTAINER: &str = "Stokaro <stokaro@users.noreply.github.com>";
const HOME: &str = "https://github.com/stokaro/viareto";
const SUMMARY: &str = "Open each link in the browser you choose";
const DESCRIPTION: [&str; 2] = [
    "Viareto takes the place of the default browser. It gets every link that you \
     click outside a browser, and opens it in the browser, the browser profile, \
     the private window or the desktop app that your rules choose.",
    "Where no rule fits, it opens your primary browser, or asks.",
];

/// Without them a desktop does not see the entry, the type of the files with
/// rules or the icon.
const NEEDED: [&str; 3] = [
    "desktop-file-utils",
    "hicolor-icon-theme",
    "shared-mime-info",
];

/// GTK loads it only when it draws, and ends the program when it is missing.
/// Fedora does not install it together with GTK.
const DRAWING: &str = "libGLESv2.so.2()(64bit)";

/// The public command must have at least one usable shell. Packages
/// have separate files so that the two shells can coexist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Part {
    Common,
    Gtk,
    Plasma,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Self::Common => "viareto",
            Self::Gtk => "viareto-gtk",
            Self::Plasma => "viareto-plasma",
        }
    }

    fn programs(self) -> &'static [&'static str] {
        match self {
            Self::Common => &PROGRAMS,
            Self::Gtk => &["viareto-gtk"],
            Self::Plasma => &["viareto-plasma"],
        }
    }

    fn summary(self) -> &'static str {
        match self {
            Self::Common => SUMMARY,
            Self::Gtk => "Desktop interface for Viareto with GTK",
            Self::Plasma => "Desktop interface for Viareto with KDE Plasma",
        }
    }

    fn debian(self, version: &str, libraries: &str) -> String {
        match self {
            Self::Common => format!(
                "Depends: {}, viareto-gtk (= {version}) | viareto-plasma (= {version}), {libraries}\n\
                 Breaks: viareto-gtk (<< {version}), viareto-gtk (>> {version}), \
                 viareto-plasma (<< {version}), viareto-plasma (>> {version})\n\
                 Recommends: xdg-utils",
                NEEDED.join(", "),
            ),
            Self::Gtk => format!("Depends: {libraries}"),
            Self::Plasma => format!(
                "Depends: {}, {}",
                qt_libraries(libraries),
                DEB_PLASMA.join(", ")
            ),
        }
    }

    fn rpm(self, version: &str) -> String {
        let require = |name: &str| format!("Requires: {name}\n");
        match self {
            Self::Common => {
                let mut lines = NEEDED.map(require).concat();
                lines.push_str(&format!(
                    "Requires: (viareto-gtk = {version}-1 or viareto-plasma = {version}-1)\n\
                     Recommends: xdg-utils\n"
                ));
                for shell in [Self::Gtk, Self::Plasma] {
                    let name = shell.name();
                    lines.push_str(&format!(
                        "Conflicts: {name} < {version}-1\nConflicts: {name} > {version}-1\n"
                    ));
                }
                lines
            }
            Self::Gtk => require(DRAWING),
            Self::Plasma => RPM_PLASMA.iter().map(|name| require(name)).collect(),
        }
    }
}

/// Ubuntu 24.04's shlibs database still has the temporary t64 names
/// for three libraries. Debian 13 and Ubuntu 26.04 dropped that suffix
/// on those packages but kept it on Core. Preserve the version bounds.
fn qt_libraries(libraries: &str) -> String {
    libraries
        .split(", ")
        .map(|dependency| match dependency.split(' ').next() {
            Some("libqt6gui6t64" | "libqt6network6t64" | "libqt6widgets6t64") => {
                let plain = dependency.replacen("t64", "", 1);
                format!("{plain} | {dependency}")
            }
            _ => dependency.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// QML imports, the desktop style, icons and display plugins are loaded
/// at runtime. Neither distribution's linker sees these dependencies.
const DEB_PLASMA: &[&str] = &[
    "breeze-icon-theme",
    "kde-style-breeze",
    "qt6-qpa-plugins",
    "qt6-svg-plugins",
    "qt6-wayland",
    "qml6-module-qtcore",
    "qml6-module-qtqml-workerscript",
    "qml6-module-qtquick",
    "qml6-module-qtquick-controls (>= 6.8)",
    "qml6-module-qtquick-dialogs",
    "qml6-module-qtquick-layouts",
    "qml6-module-qtquick-templates",
    "qml6-module-qtquick-window",
    "qml6-module-org-kde-desktop",
    "qml6-module-org-kde-kirigami",
    "qml6-module-org-kde-kirigamiaddons-components",
    "qml6-module-org-kde-kquickcontrols",
    "qml6-module-org-kde-kwindowsystem",
    "qml6-module-org-kde-layershell",
];

/// Plain package names for the test of the Plasma archive.
pub(super) fn plasma_libraries() -> String {
    DEB_PLASMA
        .iter()
        .map(|name| name.split(' ').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Fedora and openSUSE name their QML packages differently. In
/// particular, the latter puts the imports in separate packages.
const RPM_PLASMA: &[&str] = &[
    "(breeze-icon-theme or kf6-breeze-icons)",
    "(plasma-breeze-qt6 or breeze6-style)",
    "(qt6-qtdeclarative >= 6.8 or qt6-declarative-imports >= 6.8)",
    "(qt6-qtsvg or libQt6Svg6)",
    "(qt6-qtwayland or qt6-wayland-integration)",
    "kf6-qqc2-desktop-style",
    "(kf6-kirigami-addons or kirigami-addons6)",
    "((kf6-kirigami and kf6-kdeclarative and kf6-kwindowsystem and layer-shell-qt) or \
       (kf6-kirigami-imports and kf6-kdeclarative-imports and kf6-kwindowsystem-imports and layer-shell-qt6-imports))",
];

/// Where the two families want what they do not have in common.
struct Places {
    notices: &'static str,
    zsh: &'static str,
}

const DEBIAN: Places = Places {
    notices: "usr/share/doc",
    zsh: "usr/share/zsh/vendor-completions",
};
const FEDORA: Places = Places {
    notices: "usr/share/licenses",
    zsh: "usr/share/zsh/site-functions",
};

/// Build both configurations separately. Cargo gives each application
/// the same name, so take a copy before building the other one.
fn programs(root: &Path, target: &str, stripped: &Path) -> Result<()> {
    let release = target_folder(root).join(target).join("release");
    let build = |args: &[&str]| {
        let mut command = cargo_command();
        command
            .args(["build", "--locked", "--release", "--target", target])
            .args(args);
        run(root, &mut command)
    };
    let copy = |name: &str, from: &str| {
        let to = stripped.join(name);
        put(&to, &fs::read(release.join(from))?, true)?;
        run(root, Command::new("strip").arg("--strip-unneeded").arg(&to))
    };
    build(&[
        "-p",
        "viareto",
        "--no-default-features",
        "--features",
        "plasma",
    ])?;
    copy("viareto-plasma", "viareto")?;
    build(&[
        "-p",
        "viareto",
        "-p",
        "viareto-cli",
        "-p",
        "viareto-launcher",
    ])?;
    copy("viareto-gtk", "viareto")?;
    copy("viareto", "viareto-launcher")?;
    copy("viareto-cli", "viareto-cli")
}

/// Makes all packages in `folder`.
pub fn packages(root: &Path, build: &Build, folder: &Path) -> Result<Vec<PathBuf>> {
    let work = folder.join("work");
    fs::create_dir_all(&work)?;
    let stripped = work.join("programs");
    programs(root, &build.target, &stripped)?;
    let maker = Maker {
        root,
        build,
        programs: &stripped,
        work: &work,
        folder,
    };
    let mut packages = Vec::new();
    for part in [Part::Common, Part::Gtk, Part::Plasma] {
        packages.push(maker.deb(part)?);
        packages.push(maker.rpm(part)?);
    }
    for shell in [Part::Gtk, Part::Plasma] {
        packages.push(maker.archive(shell)?);
    }
    fs::remove_dir_all(&work)?;
    Ok(packages)
}

struct Maker<'a> {
    root: &'a Path,
    build: &'a Build,
    programs: &'a Path,
    work: &'a Path,
    folder: &'a Path,
}

impl Maker<'_> {
    /// The files of an installed Viareto below `stage`.
    fn install(&self, stage: &Path, places: &Places, part: Part) -> Result<()> {
        let name = part.name();
        for &program in part.programs() {
            let from = fs::read(self.programs.join(program))?;
            put(&stage.join("usr/bin").join(program), &from, true)?;
            let page = if part == Part::Common {
                self.own(&format!("{program}.1"))?
            } else {
                self.own("viareto-shell.1")?
                    .replace("SHELLNAME", program)
                    .replace("SHELLTITLE", part.summary())
            };
            let page = self.packed(program, &page)?;
            let to = format!("usr/share/man/man1/{program}.1.gz");
            put(&stage.join(to), &page, false)?;
        }
        notices(self.root, &stage.join(places.notices).join(name), belongs)?;
        let about = stage
            .join("usr/share/doc")
            .join(name)
            .join("BUILD-INFO.json");
        put(&about, self.build.info()?.as_bytes(), false)?;
        if part != Part::Common {
            return Ok(());
        }
        let share = stage.join("usr/share");
        let icons = share.join("icons/hicolor");
        for (name, folder) in [
            ("desktop", share.join("applications")),
            ("service", share.join("dbus-1/services")),
            ("xml", share.join("mime/packages")),
            ("svg", icons.join("scalable/apps")),
        ] {
            let name = format!("{ID}.{name}");
            let text = fs::read_to_string(self.root.join(SHARED).join(&name))?;
            let text = text.replace("@PROGRAM@", "/usr/bin/viareto");
            put(&folder.join(&name), text.as_bytes(), false)?;
        }
        let menu = stage.join(SHARE_MENU).join(ID);
        for (name, to) in [
            ("metadata.json", "metadata.json"),
            ("main.sh", "contents/code/main.sh"),
        ] {
            let text = fs::read_to_string(self.root.join(SHARED).join("share").join(name))?;
            let text = text.replace("@PROGRAM@", "/usr/bin/viareto");
            put(&menu.join(to), text.as_bytes(), name == "main.sh")?;
        }
        put(
            &icons.join(format!("symbolic/apps/{ID}-symbolic.svg")),
            &fs::read(self.root.join(SYMBOL))?,
            false,
        )?;
        let about = format!("{ID}.metainfo.xml");
        put(
            &share.join("metainfo").join(&about),
            self.own(&about)?.as_bytes(),
            false,
        )?;
        for (shell, to) in [
            ("bash", "usr/share/bash-completion/completions/viareto-cli"),
            ("zsh", &*format!("{}/_viareto-cli", places.zsh)),
            (
                "fish",
                "usr/share/fish/vendor_completions.d/viareto-cli.fish",
            ),
        ] {
            let mut script =
                read(Command::new(self.programs.join("viareto-cli")).args(["completions", shell]))?;
            script.push('\n');
            put(&stage.join(to), script.as_bytes(), false)?;
        }
        Ok(())
    }

    /// A file of `release/linux` with everything filled in.
    fn own(&self, name: &str) -> Result<String> {
        let text = fs::read_to_string(self.root.join(OWN).join(name))?;
        filled(&text, self.build).map_err(|error| format!("{name}: {error}").into())
    }

    /// `gzip` without a name and a time in the result.
    fn packed(&self, name: &str, text: &str) -> Result<Vec<u8>> {
        let file = self.work.join(name);
        fs::write(&file, text)?;
        let output = Command::new("gzip").arg("-9nc").arg(&file).output()?;
        if !output.status.success() {
            return Err("gzip failed".into());
        }
        Ok(output.stdout)
    }

    /// <https://www.debian.org/doc/debian-policy/>
    fn deb(&self, part: Part) -> Result<PathBuf> {
        let name = part.name();
        let stage = self.work.join("deb").join(name);
        self.install(&stage, &DEBIAN, part)?;
        let doc = stage.join(DEBIAN.notices).join(name);
        let copyright = self
            .own("copyright")?
            .replace("/doc/viareto/", &format!("/doc/{name}/"));
        put(&doc.join("copyright"), copyright.as_bytes(), false)?;
        let version = self.build.package_version();
        let news = format!(
            "{name} ({version}) unstable; urgency=medium\n\n  * See {HOME}/commits/{}\n\n \
             -- {MAINTAINER}  {}\n",
            self.build.commit, self.build.time.mail
        );
        put(
            &doc.join("changelog.gz"),
            &self.packed("changelog", &news)?,
            false,
        )?;

        // The tool wants to be in the folder of a source package.
        let source = self.work.join("source");
        fs::create_dir_all(source.join("debian"))?;
        fs::write(
            source.join("debian/control"),
            format!("Source: viareto\n\nPackage: {name}\nArchitecture: any\n"),
        )?;
        let mut libraries = Command::new("dpkg-shlibdeps");
        libraries.current_dir(&source).arg("-O");
        for program in part.programs() {
            libraries.arg(stage.join("usr/bin").join(program));
        }
        let libraries = read(&mut libraries)?;
        let libraries = libraries
            .lines()
            .find_map(|line| line.strip_prefix("shlibs:Depends="))
            .ok_or("dpkg-shlibdeps names no libraries")?;

        let architecture = match self.build.target.split('-').next() {
            Some("x86_64") => "amd64",
            Some("aarch64") => "arm64",
            other => return Err(format!("Debian has no name for {other:?}").into()),
        };
        let files = files(&stage)?;
        let mut size = 0;
        let mut sums = String::new();
        for file in &files {
            size += fs::metadata(stage.join(file))?.len().div_ceil(1024);
            let sum = read(Command::new("md5sum").current_dir(&stage).arg(file))?;
            sums.push_str(&sum);
            sums.push('\n');
        }
        let control = format!(
            "Package: {name}\nVersion: {version}\nArchitecture: {architecture}\n\
             Maintainer: {MAINTAINER}\nInstalled-Size: {size}\n\
             {}\n\
             Section: web\nPriority: optional\nHomepage: {HOME}\n\
             Description: {}\n{}",
            part.debian(&version, libraries),
            lower(part.summary()),
            wrapped(" ", " .\n"),
        );
        put(&stage.join("DEBIAN/control"), control.as_bytes(), false)?;
        put(&stage.join("DEBIAN/md5sums"), sums.as_bytes(), false)?;

        open_folders(&stage)?;
        let package = self
            .folder
            .join(format!("{name}_{version}_{architecture}.deb"));
        run(
            self.root,
            Command::new("dpkg-deb")
                .env("SOURCE_DATE_EPOCH", &self.build.time.seconds)
                .args(["--root-owner-group", "-Zxz", "--build"])
                .arg(&stage)
                .arg(&package),
        )?;
        Ok(package)
    }

    /// <https://rpm.org/docs/latest/manual/spec.html>. `rpmbuild` finds the
    /// libraries itself, by their names in the programs.
    fn rpm(&self, part: Part) -> Result<PathBuf> {
        let name = part.name();
        let stage = self.work.join("rpm").join(name);
        self.install(&stage, &FEDORA, part)?;
        open_folders(&stage)?;
        let architecture = self.build.target.split('-').next().unwrap_or_default();
        let version = self.build.package_version();
        let needed = part.rpm(&version);
        let files: String = files(&stage)?
            .iter()
            .map(|file| {
                let kind = if file.starts_with(FEDORA.notices) {
                    "%license "
                } else {
                    ""
                };
                format!("{kind}/{file}\n")
            })
            .collect();
        let mut folders = [
            format!("%dir /{}/{}\n", FEDORA.notices, name),
            format!("%dir /{}/{}/licenses\n", FEDORA.notices, name),
            format!("%dir /usr/share/doc/{name}\n"),
        ]
        .concat();
        if part == Part::Common {
            // The share menu folders normally come with KDE, which
            // need not be installed on a GTK desktop.
            let menu = Path::new(SHARE_MENU).join(ID).join("contents/code");
            for folder in menu
                .ancestors()
                .take_while(|p| *p != Path::new("usr/share"))
            {
                folders.push_str(&format!("%dir /{}\n", folder.display()));
            }
        }
        let summary = part.summary();
        let spec = format!(
            "Name: {name}\nVersion: {version}\nRelease: 1\nSummary: {summary}\n\
             License: {}\nURL: {HOME}\nBugURL: {HOME}/issues\nVendor: Stokaro\n\
             {needed}\n\
             %description\n{}\n\
             %install\ncp -a {}/. %{{buildroot}}/\n\n\
             %files\n{folders}{files}\n\
             %changelog\n* {} {MAINTAINER} - {version}-1\n- See {HOME}/commits/{}\n",
            licenses(self.root, &self.build.target)?,
            wrapped("", "\n"),
            stage.display(),
            self.build.time.rpm,
            self.build.commit,
        );
        let file = self.work.join("viareto.spec");
        fs::write(&file, spec)?;
        let top = self.work.join("rpmbuild");
        let mut command = Command::new("rpmbuild");
        command
            .env("SOURCE_DATE_EPOCH", &self.build.time.seconds)
            .args(["-bb", "--quiet", "--target", architecture]);
        for (name, value) in [
            ("_topdir", &*top.to_string_lossy()),
            // The one of the system is not there on Debian.
            ("_dbpath", &*top.join("database").to_string_lossy()),
            ("_rpmdir", &*self.folder.to_string_lossy()),
            ("_rpmfilename", "%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}.rpm"),
            // The programs have no symbols any more, and nothing is compiled.
            ("debug_package", "%{nil}"),
            ("__os_install_post", "%{nil}"),
            ("_build_id_links", "none"),
            ("_binary_payload", "w19.zstdio"),
            ("_buildhost", "localhost"),
            ("use_source_date_epoch_as_buildtime", "1"),
            ("clamp_mtime_to_source_date_epoch", "1"),
        ] {
            command.arg("--define").arg(format!("{name} {value}"));
        }
        run(self.root, command.arg(&file))?;
        let package = self
            .folder
            .join(format!("{name}-{version}-1.{architecture}.rpm"));
        if !package.is_file() {
            return Err(format!("rpmbuild made no {}", package.display()).into());
        }
        Ok(package)
    }

    /// The programs and the notices. Viareto writes the files for the desktop
    /// itself when it becomes the default browser.
    fn archive(&self, shell: Part) -> Result<PathBuf> {
        // The folder has this name too, and `xdg-open` finds no program whose
        // path has a character that needs quotes, such as "~".
        let prefix = if shell == Part::Gtk {
            "viareto"
        } else {
            shell.name()
        };
        let name = format!(
            "{prefix}-{}-{}",
            self.build.file_version(),
            self.build.target
        );
        let stage = self.work.join("archive");
        let folder = stage.join(&name);
        for program in PROGRAMS.into_iter().chain([shell.name()]) {
            let from = fs::read(self.programs.join(program))?;
            put(&folder.join(program), &from, true)?;
        }
        notices(self.root, &folder, belongs)?;
        put(
            &folder.join("INSTALL.txt"),
            self.own("INSTALL.txt")?
                .replace("SHELLNAME", shell.name())
                .as_bytes(),
            false,
        )?;
        put(
            &folder.join("BUILD-INFO.json"),
            self.build.info()?.as_bytes(),
            false,
        )?;
        open_folders(&stage)?;
        let package = self.folder.join(format!("{name}.tar.gz"));
        run(
            self.root,
            Command::new("tar")
                .args(["--sort=name", "--owner=0", "--group=0", "--numeric-owner"])
                .arg(format!("--mtime=@{}", self.build.time.seconds))
                .args(["--use-compress-program=gzip -9n", "-cf"])
                .arg(&package)
                .arg("-C")
                .arg(&stage)
                .arg(&name),
        )?;
        Ok(package)
    }
}

/// Whether a file of `licenses/` is about something in a package for Linux.
/// The license of the other two shells is not, and the rest is for those who
/// write the list.
fn belongs(name: &str) -> bool {
    name == "dependencies.md" || (name.ends_with(".txt") && !name.starts_with("PolyForm"))
}

fn filled(text: &str, build: &Build) -> std::result::Result<String, String> {
    let kind = if build.version.contains('-') {
        "development"
    } else {
        "stable"
    };
    let text = text
        .replace("@VERSION@", &build.package_version())
        .replace("@DATE@", &build.time.day)
        .replace("@KIND@", kind)
        .replace("@SCREENSHOTS@", &build.commit);
    match text.split('@').nth(1) {
        Some(left) if !left.is_empty() && left.bytes().all(|byte| byte.is_ascii_uppercase()) => {
            Err(format!("nothing fills in @{left}@"))
        }
        _ => Ok(text),
    }
}

/// Debian does not want a summary to begin like a sentence.
fn lower(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

/// The description in lines of at most 72 characters.
fn wrapped(before: &str, between: &str) -> String {
    let paragraphs = DESCRIPTION.map(|text| {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last().map_or(0, String::len);
            if line > 0 && line + 1 + word.len() > 72 {
                lines.push(String::new());
            }
            if let Some(line) = lines.last_mut() {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
            }
        }
        let lines = lines.iter().map(|line| format!("{before}{line}\n"));
        lines.collect::<String>()
    });
    paragraphs.join(between)
}

/// Gives the folders the rights that a package needs, whatever the user's own
/// ones are. `put` does it for the files.
fn open_folders(stage: &Path) -> Result<()> {
    let mut command = Command::new("find");
    command.arg(stage).args(["-type", "d"]);
    run(stage, command.args(["-exec", "chmod", "755", "{}", "+"]))
}

#[cfg(test)]
mod tests {
    use super::super::tests::build;
    use super::*;

    #[test]
    fn every_file_of_the_packages_can_be_filled_in() {
        let root = crate::workspace_root().unwrap();
        for file in fs::read_dir(root.join(OWN)).unwrap() {
            let file = file.unwrap().path();
            let text = fs::read_to_string(&file).unwrap();
            for version in ["1.2.3", "1.2.3-dev"] {
                let text = filled(&text, &build(version));
                assert!(text.is_ok(), "{}: {text:?}", file.display());
            }
        }
        assert!(filled("@NAME@", &build("1.2.3")).is_err());
        assert!(filled("a@example.com", &build("1.2.3")).is_ok());
    }

    #[test]
    fn a_package_has_the_notices_of_what_is_in_it() {
        assert!(belongs("dependencies.md"));
        assert!(belongs("browsers-MIT.txt"));
        assert!(!belongs("PolyForm-Strict-1.0.0.txt"));
        assert!(!belongs("README.md"));
        assert!(!belongs("dependencies.lock.json"));
        let root = crate::workspace_root().unwrap();
        let notices = fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md")).unwrap();
        for link in notices.split("](licenses/").skip(1) {
            let name = link.split(')').next().unwrap();
            assert!(belongs(name) || name == "README.md", "{name}");
        }
    }

    #[test]
    fn only_the_three_qt_libraries_get_an_alternative() {
        let control = qt_libraries(
            "libc6 (>= 2.39), libqt6core6t64 (>= 6.4), libqt6gui6t64 (>= 6.4), libqt6network6t64 (>= 6.1), libqt6widgets6t64, libqt6quick6",
        );
        assert_eq!(
            control,
            "libc6 (>= 2.39), libqt6core6t64 (>= 6.4), libqt6gui6 (>= 6.4) | libqt6gui6t64 (>= 6.4), libqt6network6 (>= 6.1) | libqt6network6t64 (>= 6.1), libqt6widgets6 | libqt6widgets6t64, libqt6quick6"
        );
        assert_eq!(qt_libraries("libqt6gui6 (>= 6.8)"), "libqt6gui6 (>= 6.8)");
    }

    #[test]
    fn the_public_package_needs_a_matching_shell() {
        let version = "1.2.3~dev+4";
        let deb = Part::Common.debian(version, "libc6");
        let rpm = Part::Common.rpm(version);
        assert!(deb.contains("viareto-gtk (= 1.2.3~dev+4) | viareto-plasma (= 1.2.3~dev+4)"));
        assert!(
            rpm.contains(
                "Requires: (viareto-gtk = 1.2.3~dev+4-1 or viareto-plasma = 1.2.3~dev+4-1)"
            )
        );
        for part in [Part::Gtk, Part::Plasma] {
            for op in ["<", ">"] {
                let name = part.name();
                assert!(deb.contains(&format!("{name} ({op}{op} {version})")));
                assert!(rpm.contains(&format!("Conflicts: {name} {op} {version}-1")));
            }
            assert_eq!(part.programs(), [part.name()]);
        }
        assert!(!Part::Gtk.debian(version, "libc6").contains("qml"));
        assert!(
            Part::Plasma
                .debian(version, "libc6")
                .contains("qml6-module-org-kde-kwindowsystem")
        );
        assert!(!Part::Gtk.rpm(version).contains("kf6"));
        assert!(
            Part::Plasma
                .rpm(version)
                .contains("layer-shell-qt6-imports")
        );
    }

    #[test]
    fn the_description_fits_a_terminal() {
        let text = wrapped(" ", " .\n");
        assert!(text.lines().all(|line| line.len() <= 73), "{text}");
        assert!(text.contains("\n .\n Where no rule fits"));
        assert_eq!(lower(SUMMARY), "open each link in the browser you choose");
    }
}
