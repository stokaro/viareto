//! The installer for Windows and the archive, for one architecture each.
//!
//! The installer is an MSI that WiX makes of `release/windows/Viareto.wxs`.
//! `docs/decisions/windows-packages.md` has the reasons for both.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Build, PROGRAMS, files, find, folder, hash, name_of, notices, programs, put};
use crate::runtime::{self, MARKER, architecture, download, system_program, unpack};
use crate::{Options, Result, run, target_folder};

/// WiX 6 and later ask for a fee from those who sell a program.
const WIX: &str = "5.0.2";
const WIX_SHA256: &str = "f30ef0c74e2a986126539c5780be93ac24e8136eaf723b1937b26272703ae173";
const INSTALLER: &str = "release/windows/Viareto.wxs";
const ICON: &str = "apps/viareto/windows/Viareto.ico";
/// What the program writes when it registers itself.
pub const REGISTRATION: &str = "crates/system/windows/registration.json";
/// The description of the package for winget.
const WINGET: &str = "release/windows/winget";
/// In the order that the description has.
const TARGETS: [&str; 2] = ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"];
/// The component with the registration keeps this identity in all versions.
const COMPONENT: &str = "B1DC6F9C-D251-4385-B47E-6CCA90F610E8";
/// The libraries of Visual C++ that a new Windows does not have.
const MISSING: &[&str] = &["vcruntime", "msvcp", "concrt", "vccorlib", "vcomp", "mfc"];

/// The same programs, runtime and notices go to all three Windows formats.
pub(super) fn stage(root: &Path, build: &Build, stage: &Path) -> Result<()> {
    let target = &build.target;
    let options = Options {
        target: Some(target.clone()),
        release: true,
    };
    runtime::runtime(root, &options)?;
    let built = programs(root, target, &[])?;

    for program in PROGRAMS {
        let program = format!("{program}.exe");
        put(
            &stage.join(&program),
            &fs::read(built.join(&program))?,
            true,
        )?;
    }
    let winui = runtime::folder(root, architecture(target)?);
    for file in files(&winui)?.iter().filter(|file| *file != MARKER) {
        put(&stage.join(file), &fs::read(winui.join(file))?, false)?;
    }
    // The notices of Windows show it.
    let icon = root.join(ICON);
    put(&stage.join(name_of(&icon)?), &fs::read(&icon)?, false)?;
    needs_nothing_else(stage, architecture(target)?)?;
    let about = stage.join("About");
    notices(root, &about, belongs)?;
    put(
        &about.join("BUILD-INFO.json"),
        build.info()?.as_bytes(),
        false,
    )?;
    Ok(())
}

pub fn packages(root: &Path, build: &Build, folder: &Path) -> Result<Vec<PathBuf>> {
    let target = &build.target;
    let name = format!("viareto-{}-{target}", build.file_version());
    let work = folder.join("work");
    let stage = work.join(&name);
    self::stage(root, build, &stage)?;
    let readme = fs::read_to_string(root.join("release/windows/README.txt"))?;
    let readme = readme
        .replace("@VERSION@", &build.version)
        .replace("@TARGET@", target)
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    put(&stage.join("README.txt"), readme.as_bytes(), false)?;

    // Nothing signs them yet: <https://github.com/stokaro/viareto/issues/3>.
    let archive = folder.join(format!("{name}-unsigned.zip"));
    run(
        root,
        Command::new(system_program("tar"))
            .args(["-a", "-c", "-f"])
            .arg(&archive)
            .arg("-C")
            .arg(&work)
            .arg(&name),
    )?;
    let installer = folder.join(format!("{name}-unsigned.msi"));
    let version = number(&build.version);
    make(root, target, &stage, version, false, &installer)?;
    fs::remove_dir_all(&work)?;
    Ok(vec![installer, archive])
}

/// An installer with a lower version and one more file, made of the archive.
/// A check of the upgrade begins with it.
pub fn older(root: &Path, target: &str, archive: &Path, work: &Path) -> Result<PathBuf> {
    if work.exists() {
        fs::remove_dir_all(work)?;
    }
    fs::create_dir_all(work)?;
    unpack(root, archive, work, &[])?;
    let stage = fs::read_dir(work)?.next().ok_or("the archive is empty")??;
    let installer = work.join("older.msi");
    make(root, target, &stage.path(), "0.0.1", true, &installer)?;
    fs::remove_dir_all(stage.path())?;
    Ok(installer)
}

/// Writes the files for winget, from the installers for both architectures in
/// the folders where `package` puts them.
pub fn winget(root: &Path) -> Result<()> {
    let mut installers = Vec::new();
    for target in TARGETS {
        let installer = find(&folder(root, target), ".msi")?;
        installers.push((name_of(&installer)?, hash(&installer)?));
    }
    let to = target_folder(root).join("package/winget");
    if to.exists() {
        fs::remove_dir_all(&to)?;
    }
    let from = root.join(WINGET);
    for name in files(&from)? {
        let text = fs::read_to_string(from.join(&name))?;
        let text = manifest(&text, env!("CARGO_PKG_VERSION"), &installers);
        put(&to.join(&name), text.as_bytes(), false)?;
    }
    println!("{}", to.display());
    Ok(())
}

fn manifest(text: &str, version: &str, installers: &[(String, String)]) -> String {
    let mut text = text.replace("@VERSION@", version);
    for (place, (name, sum)) in ["X64", "ARM64"].iter().zip(installers) {
        // A link has no plus sign that means itself.
        text = text
            .replace(&format!("@{place}@"), &name.replace('+', "%2B"))
            .replace(&format!("@{place}_SHA256@"), &sum.to_uppercase());
    }
    text
}

/// The part of a version that an MSI can have. The builds before a release
/// take the place of each other, because the installer allows it.
fn number(version: &str) -> &str {
    version.split(['-', '+']).next().unwrap_or(version)
}

fn make(
    root: &Path,
    target: &str,
    stage: &Path,
    version: &str,
    is_older: bool,
    to: &Path,
) -> Result<()> {
    let wix = wix(root)?;
    let work = to.with_extension("wix");
    fs::create_dir_all(&work)?;
    let registration = work.join("Registration.wxs");
    let values = fs::read_to_string(root.join(REGISTRATION))?;
    fs::write(&registration, source(&values)?)?;
    let set = |name: &str, value: &Path| format!("{name}={}", value.display());
    let mut command = Command::new("dotnet");
    command
        .arg(&wix)
        .args(["build", "-nologo", "-pdbtype", "none"])
        .args(["-arch", architecture(target)?])
        .args(["-d", &set("Payload", stage)])
        .args(["-d", &set("Icon", &root.join(ICON))])
        .args(["-d", &format!("Version={version}")]);
    if is_older {
        command.args(["-d", "Older=1"]);
    }
    run(
        root,
        command
            .arg(root.join(INSTALLER))
            .arg(&registration)
            .arg("-intermediateFolder")
            .arg(work.join("build"))
            .arg("-o")
            .arg(to),
    )?;
    // The rules of Windows Installer, without three that do not fit. ICE40
    // warns of any REINSTALLMODE, ICE57 takes the entry in the Start menu for
    // one of all users, and ICE61 does not want a version to replace itself.
    run(
        root,
        Command::new("dotnet")
            .arg(&wix)
            .args(["msi", "validate", "-nologo"])
            .args(["-sice", "ICE40", "-sice", "ICE57", "-sice", "ICE61"])
            .arg("-intermediateFolder")
            .arg(work.join("validate"))
            .arg(to),
    )?;
    fs::remove_dir_all(&work)?;
    Ok(())
}

/// Brings WiX. It only makes the installer, and nothing of it is inside.
fn wix(root: &Path) -> Result<PathBuf> {
    let folder = target_folder(root).join("wix").join(WIX);
    let program = folder.join("tools/net6.0/any/wix.dll");
    if program.is_file() {
        return Ok(program);
    }
    // The name appears only when everything is there. A cache of CI can bring
    // the folder back without the program.
    let work = folder.with_extension("new");
    for old in [&work, &folder] {
        if old.exists() {
            fs::remove_dir_all(old)?;
        }
    }
    fs::create_dir_all(&work)?;
    let package = work.join("wix.zip");
    download(root, "wix", WIX, WIX_SHA256, &package)?;
    unpack(root, &package, &work, &["tools"])?;
    fs::remove_file(&package)?;
    fs::rename(&work, &folder)?;
    Ok(program)
}

/// The registration as WiX wants it.
fn source(values: &str) -> Result<String> {
    let values: Vec<(String, String, String)> = serde_json::from_str(values)?;
    let mut rows = String::new();
    let mut own: Vec<&str> = Vec::new();
    for (at, (key, name, text)) in values.iter().enumerate() {
        // The keys that Viareto shares with others stay, and so does what the
        // others have there.
        let is_shared = key == r"Software\RegisteredApplications";
        let is_inside = own.iter().any(|own| {
            key.strip_prefix(own)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
        });
        if !is_shared && !is_inside {
            own.push(key);
            rows.push_str(&format!(
                "        <RegistryKey Root=\"HKCU\" Key=\"{}\" ForceDeleteOnUninstall=\"yes\" />\n",
                escaped(key)
            ));
        }
        let name = match name.as_str() {
            "" => String::new(),
            name => format!(" Name=\"{}\"", escaped(name)),
        };
        // The name of the folder has a backslash at its end.
        let text = escaped(text)
            .replace("@PROGRAM@", "[INSTALLFOLDER]viareto.exe")
            .replace(r"@FOLDER@\", "[INSTALLFOLDER]");
        let is_first = if at == 0 { " KeyPath=\"yes\"" } else { "" };
        rows.push_str(&format!(
            "        <RegistryValue Root=\"HKCU\" Key=\"{}\"{name} Type=\"string\" \
             Value=\"{text}\"{is_first} />\n",
            escaped(key)
        ));
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Fragment>
    <ComponentGroup Id="Registration" Directory="INSTALLFOLDER">
      <Component Id="Registration" Guid="{COMPONENT}">
{rows}      </Component>
    </ComponentGroup>
  </Fragment>
</Wix>
"#
    ))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// Whether a file of `licenses/` is about something in the packages.
fn belongs(name: &str) -> bool {
    name == "dependencies.md" || name.ends_with(".txt")
}

/// Viareto has to start on a new Windows, so no file may want a library that
/// another installer brings.
fn needs_nothing_else(stage: &Path, arch: &str) -> Result<()> {
    let expected = match arch {
        "x64" => 0x8664,
        "arm64" => 0xaa64,
        _ => return Err(format!("unknown Windows architecture {arch}").into()),
    };
    for name in files(stage)? {
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".exe") && !lower.ends_with(".dll") {
            continue;
        }
        let (machine, libraries) = imports(&fs::read(stage.join(&name))?)
            .ok_or_else(|| format!("{name} is no program for Windows"))?;
        if machine != expected {
            return Err(format!("{name} is not for {arch} (machine {machine:#06x})").into());
        }
        let is_own = PROGRAMS.iter().any(|own| lower == format!("{own}.exe"));
        for library in libraries {
            let library = library.to_ascii_lowercase();
            let is_missing = MISSING.iter().any(|start| library.starts_with(start));
            // Windows has these, but then our own runtime is not linked in.
            let is_shared =
                library.starts_with("api-ms-win-crt-") || library.starts_with("ucrtbase");
            if is_missing || (is_own && is_shared) {
                return Err(format!("{name} needs {library}").into());
            }
        }
    }
    Ok(())
}

/// The COFF machine type and the libraries that the program loads, at its start or later.
/// <https://learn.microsoft.com/en-us/windows/win32/debug/pe-format>
fn imports(file: &[u8]) -> Option<(u16, Vec<String>)> {
    let word = |at: usize| Some(u16::from_le_bytes(file.get(at..at + 2)?.try_into().ok()?));
    let double = |at: usize| {
        let bytes = file.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(bytes)).ok()
    };
    let head = double(0x3C)?;
    if file.get(head..head + 4)? != b"PE\0\0" {
        return None;
    }
    let sections = usize::from(word(head + 6)?);
    let optional = head + 24;
    let table = optional + usize::from(word(head + 20)?);
    // Only programs with 64 bits.
    if word(optional)? != 0x20B {
        return None;
    }
    // Where a place in the memory is in the file.
    let place = |address: usize| {
        (0..sections).find_map(|number| {
            let section = table + 40 * number;
            let start = double(section + 12)?;
            let inside = address.checked_sub(start)?;
            (inside < double(section + 16)?).then_some(double(section + 20)? + inside)
        })
    };
    let mut found = Vec::new();
    // The two lists, the size of their rows and the place of the name there.
    for (list, size, name) in [(1, 20, 12), (13, 32, 4)] {
        let address = double(optional + 112 + 8 * list)?;
        if address == 0 {
            continue;
        }
        let mut row = place(address)?;
        while double(row + name)? != 0 {
            let text = file.get(place(double(row + name)?)?..)?;
            let end = text.iter().position(|byte| *byte == 0)?;
            found.push(String::from_utf8_lossy(&text[..end]).into_owned());
            row += size;
        }
    }
    Some((word(head + 4)?, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installer_writes_what_the_program_does() {
        let values = include_str!("../../../crates/system/windows/registration.json");
        let source = source(values).unwrap();
        let count = |part: &str| source.matches(part).count();
        let list: Vec<(String, String, String)> = serde_json::from_str(values).unwrap();
        assert_eq!(count("<RegistryValue "), list.len());
        assert_eq!(count("KeyPath="), 1);
        // The four classes, the ending of the files, the application and the
        // browser.
        assert_eq!(count("<RegistryKey "), 7);
        assert!(source.contains(
            r#"Value="&quot;[INSTALLFOLDER]viareto.exe&quot; --open-link &quot;%1&quot;""#
        ));
        assert!(!source.contains('@'));
        assert!(source.contains(r#"Value="[INSTALLFOLDER]Viareto.ico""#));
        let shared = r#"<RegistryKey Root="HKCU" Key="Software\RegisteredApplications""#;
        assert!(!source.contains(shared));
    }

    #[test]
    fn the_files_for_winget_are_filled() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let installers = [("a+b.msi", "0a"), ("c.msi", "1f")]
            .map(|(name, sum)| (name.to_owned(), sum.to_owned()));
        let names = files(&root.join(WINGET)).unwrap();
        assert_eq!(names.len(), 3);
        let mut all = String::new();
        for name in names {
            let text = fs::read_to_string(root.join(WINGET).join(name)).unwrap();
            all.push_str(&manifest(&text, "1.2.3", &installers));
        }
        assert!(!all.contains('@'), "{all}");
        assert_eq!(all.matches("PackageVersion: 1.2.3\n").count(), 3);
        assert!(all.contains("/v1.2.3/a%2Bb.msi\n  InstallerSha256: 0A\n"));
        assert!(all.contains("/v1.2.3/c.msi\n  InstallerSha256: 1F\n"));
        // Windows learns the same types from the registration.
        let values = include_str!("../../../crates/system/windows/registration.json");
        for ending in ["htm", "html", "shtml", "viareto-rules", "xht", "xhtml"] {
            assert!(all.contains(&format!("\n- {ending}\n")), "{ending}");
            assert!(values.contains(&format!(".{ending}\"")), "{ending}");
        }
    }

    #[test]
    fn a_version_before_the_release_has_its_number() {
        assert_eq!(number("0.1.0-dev"), "0.1.0");
        assert_eq!(number("1.2.3"), "1.2.3");
    }

    /// A program with one section and one library in each list.
    fn program() -> Vec<u8> {
        let mut file = vec![0; 0x400];
        let mut set = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        set(0x3C, &0x80_u32.to_le_bytes());
        set(0x80, b"PE\0\0");
        set(0x84, &0x8664_u16.to_le_bytes());
        set(0x86, &1_u16.to_le_bytes());
        set(0x94, &240_u16.to_le_bytes());
        set(0x98, &0x20B_u16.to_le_bytes());
        set(0x98 + 112 + 8, &0x1000_u32.to_le_bytes());
        set(0x98 + 112 + 8 * 13, &0x1040_u32.to_le_bytes());
        let section = 0x98 + 240;
        set(section + 12, &0x1000_u32.to_le_bytes());
        set(section + 16, &0x200_u32.to_le_bytes());
        set(section + 20, &0x200_u32.to_le_bytes());
        set(0x200 + 12, &0x1100_u32.to_le_bytes());
        set(0x240 + 4, &0x1110_u32.to_le_bytes());
        set(0x300, b"KERNEL32.dll\0");
        set(0x310, b"VCRUNTIME140.dll\0");
        file
    }

    #[test]
    fn the_libraries_of_a_program_are_found() {
        let file = program();
        assert_eq!(
            imports(&file).unwrap().1,
            ["KERNEL32.dll", "VCRUNTIME140.dll"]
        );
        assert_eq!(imports(&file[..0x250]), None);
        assert_eq!(imports(b"MZ"), None);

        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.dll"), &file).unwrap();
        let error = needs_nothing_else(folder.path(), "x64").unwrap_err();
        assert_eq!(error.to_string(), "a.dll needs vcruntime140.dll");
        let error = needs_nothing_else(folder.path(), "arm64").unwrap_err();
        assert_eq!(error.to_string(), "a.dll is not for arm64 (machine 0x8664)");
        let mut arm = file;
        arm[0x84..0x86].copy_from_slice(&0xaa64_u16.to_le_bytes());
        arm[0x244..0x248].fill(0); // No delay-loaded library.
        fs::write(folder.path().join("a.dll"), arm).unwrap();
        needs_nothing_else(folder.path(), "arm64").unwrap();
        assert!(needs_nothing_else(folder.path(), "x64").is_err());
    }
}
