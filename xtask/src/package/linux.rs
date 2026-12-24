//! The packages for Linux: deb, rpm, and an archive for everything else.
//!
//! The tools of the distributions make them, so that the names of the
//! libraries that a program needs come from the distributions as well.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Build, PROGRAMS, licenses, read};
use crate::{Result, run};

const ID: &str = "com.stokaro.viareto";
/// The files that Viareto writes itself when no package did.
const SHARED: &str = "crates/system/linux";
const OWN: &str = "release/linux";
const SYMBOL: &str = "crates/platform-linux/icons/com.stokaro.viareto-outline-symbolic.svg";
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

/// Where the two families want what they do not have in common.
struct Places {
    notices: &'static str,
    zsh: &'static str,
}

const DEBIAN: Places = Places {
    notices: "usr/share/doc/viareto",
    zsh: "usr/share/zsh/vendor-completions",
};
const FEDORA: Places = Places {
    notices: "usr/share/licenses/viareto",
    zsh: "usr/share/zsh/site-functions",
};

/// Makes all packages in `folder`.
pub fn packages(
    root: &Path,
    build: &Build,
    programs: &Path,
    folder: &Path,
) -> Result<Vec<PathBuf>> {
    let work = folder.join("work");
    fs::create_dir_all(&work)?;
    let stripped = work.join("programs");
    for program in PROGRAMS {
        let to = stripped.join(program);
        put(&to, &fs::read(programs.join(program))?, true)?;
        run(root, Command::new("strip").arg("--strip-unneeded").arg(&to))?;
    }
    let maker = Maker {
        root,
        build,
        programs: &stripped,
        work: &work,
        folder,
    };
    let packages = vec![maker.deb()?, maker.rpm()?, maker.archive()?];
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
    fn install(&self, stage: &Path, places: &Places) -> Result<()> {
        for program in PROGRAMS {
            let from = fs::read(self.programs.join(program))?;
            put(&stage.join("usr/bin").join(program), &from, true)?;
            let page = self.own(&format!("{program}.1"))?;
            let page = self.packed(program, &page)?;
            let to = format!("usr/share/man/man1/{program}.1.gz");
            put(&stage.join(to), &page, false)?;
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
        self.notices(&stage.join(places.notices))?;
        let about = stage.join("usr/share/doc/viareto/BUILD-INFO.json");
        put(&about, self.build.info()?.as_bytes(), false)
    }

    /// The licenses of Viareto on Linux, and of what it contains.
    fn notices(&self, to: &Path) -> Result<()> {
        for name in ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"] {
            put(&to.join(name), &fs::read(self.root.join(name))?, false)?;
        }
        for file in fs::read_dir(self.root.join("licenses"))? {
            let file = file?.path();
            let name = super::name_of(&file)?;
            if belongs(&name) {
                put(&to.join("licenses").join(name), &fs::read(&file)?, false)?;
            }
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
    fn deb(&self) -> Result<PathBuf> {
        let stage = self.work.join("deb");
        self.install(&stage, &DEBIAN)?;
        let doc = stage.join("usr/share/doc/viareto");
        put(
            &doc.join("copyright"),
            self.own("copyright")?.as_bytes(),
            false,
        )?;
        let version = self.build.package_version();
        let news = format!(
            "viareto ({version}) unstable; urgency=medium\n\n  * See {HOME}/commits/{}\n\n \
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
            "Source: viareto\n\nPackage: viareto\nArchitecture: any\n",
        )?;
        let mut libraries = Command::new("dpkg-shlibdeps");
        libraries.current_dir(&source).arg("-O");
        for program in PROGRAMS {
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
            "Package: viareto\nVersion: {version}\nArchitecture: {architecture}\n\
             Maintainer: {MAINTAINER}\nInstalled-Size: {size}\n\
             Depends: {}, {libraries}\nRecommends: xdg-utils\n\
             Section: web\nPriority: optional\nHomepage: {HOME}\n\
             Description: {}\n{}",
            NEEDED.join(", "),
            lower(SUMMARY),
            wrapped(" ", " .\n"),
        );
        put(&stage.join("DEBIAN/control"), control.as_bytes(), false)?;
        put(&stage.join("DEBIAN/md5sums"), sums.as_bytes(), false)?;

        open_folders(&stage)?;
        let package = self
            .folder
            .join(format!("viareto_{version}_{architecture}.deb"));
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
    fn rpm(&self) -> Result<PathBuf> {
        let stage = self.work.join("rpm");
        self.install(&stage, &FEDORA)?;
        open_folders(&stage)?;
        let architecture = self.build.target.split('-').next().unwrap_or_default();
        let version = self.build.package_version();
        let needed: String = NEEDED.map(|name| format!("Requires: {name}\n")).concat();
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
        let folders = [FEDORA.notices, "usr/share/doc/viareto"];
        let folders: String = folders.map(|folder| format!("%dir /{folder}\n")).concat();
        let spec = format!(
            "Name: viareto\nVersion: {version}\nRelease: 1\nSummary: {SUMMARY}\n\
             License: {}\nURL: {HOME}\nBugURL: {HOME}/issues\nVendor: Stokaro\n\
             {needed}Requires: {DRAWING}\nRecommends: xdg-utils\n\n\
             %description\n{}\n\
             %install\ncp -a {}/. %{{buildroot}}/\n\n\
             %files\n{folders}%dir /{}/licenses\n{files}\n\
             %changelog\n* {} {MAINTAINER} - {version}-1\n- See {HOME}/commits/{}\n",
            licenses(self.root, &self.build.target)?,
            wrapped("", "\n"),
            stage.display(),
            FEDORA.notices,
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
            .join(format!("viareto-{version}-1.{architecture}.rpm"));
        if !package.is_file() {
            return Err(format!("rpmbuild made no {}", package.display()).into());
        }
        Ok(package)
    }

    /// The programs and the notices. Viareto writes the files for the desktop
    /// itself when it becomes the default browser.
    fn archive(&self) -> Result<PathBuf> {
        // The folder has this name too, and `xdg-open` finds no program whose
        // path has a character that needs quotes, such as "~".
        let version = self.build.package_version().replace('~', "-");
        let name = format!("viareto-{version}-{}", self.build.target);
        let stage = self.work.join("archive");
        let folder = stage.join(&name);
        for program in PROGRAMS {
            let from = fs::read(self.programs.join(program))?;
            put(&folder.join(program), &from, true)?;
        }
        self.notices(&folder)?;
        put(
            &folder.join("INSTALL.txt"),
            self.own("INSTALL.txt")?.as_bytes(),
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

fn put(file: &Path, content: &[u8], is_program: bool) -> Result<()> {
    let folder = file.parent().ok_or("a file needs a folder")?;
    fs::create_dir_all(folder)?;
    fs::write(file, content)?;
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
    fn the_description_fits_a_terminal() {
        let text = wrapped(" ", " .\n");
        assert!(text.lines().all(|line| line.len() <= 73), "{text}");
        assert!(text.contains("\n .\n Where no rule fits"));
        assert_eq!(lower(SUMMARY), "open each link in the browser you choose");
    }
}
