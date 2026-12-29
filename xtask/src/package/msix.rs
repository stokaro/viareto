//! An unsigned identity for development, separate from the installer and the
//! archive. The Microsoft Store assigns a different identity.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Build, files, put, target, windows};
use crate::runtime::architecture;
use crate::{Options, Result, run, target_folder};

const MANIFEST: &str = "AppxManifest.xml";
const TEMPLATE: &str = include_str!("../../../release/windows/AppxManifest.xml");

pub fn msix(root: &Path, options: &Options) -> Result<()> {
    if !cfg!(windows) {
        return Err("the development MSIX needs the Windows SDK on Windows".into());
    }
    let target = target(options)?;
    let arch = architecture(&target)?;
    let tool = make_appx()?;
    let build = Build::read(root, &target)?;
    let folder = target_folder(root).join("msix").join(&target);
    let work = folder.join("work");
    if work.exists() {
        fs::remove_dir_all(&work)?;
    }
    let layout = work.join("layout");
    windows::stage(root, &build, &layout)?;
    let icon = fs::read(layout.join("Viareto.ico"))?;
    put(&layout.join("Assets/Viareto.png"), logo(&icon)?, false)?;
    put(&layout.join(MANIFEST), manifest(&build)?.as_bytes(), false)?;

    let package = work.join(format!("Viareto-Development-{arch}.msix"));
    let unpacked = work.join("unpacked");
    // MakeAppx checks the manifest schema and the files it names by default.
    for (action, directory) in [("pack", &layout), ("unpack", &unpacked)] {
        run(
            root,
            Command::new(&tool)
                .args([action, "/o", "/d"])
                .arg(directory)
                .arg("/p")
                .arg(&package),
        )?;
    }
    let count = verify(&layout, &unpacked)?;
    let checked = folder.join(super::name_of(&package)?);
    fs::rename(package, &checked)?;
    fs::remove_dir_all(work)?;
    println!("Verified {count} files in {}", checked.display());
    Ok(())
}

fn make_appx() -> Result<PathBuf> {
    let program = |bin: &Path| {
        // The tool runs on the build host, independently of the payload.
        let hosts = if cfg!(target_arch = "aarch64") {
            &["arm64", "x64", "x86"][..]
        } else {
            &["x64", "x86"][..]
        };
        hosts
            .iter()
            .map(|arch| bin.join(arch).join("makeappx.exe"))
            .find(|path| path.is_file())
    };
    if let Some(bin) = env::var_os("WindowsSdkVerBinPath")
        && let Some(tool) = program(Path::new(&bin))
    {
        return Ok(tool);
    }
    let base = env::var_os("ProgramFiles(x86)").ok_or("no Windows SDK folder")?;
    let bin = Path::new(&base).join("Windows Kits/10/bin");
    let mut tools = Vec::new();
    for entry in fs::read_dir(bin)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Ok(version) = name
            .split('.')
            .map(str::parse::<u32>)
            .collect::<std::result::Result<Vec<_>, _>>()
            && version.len() == 4
            && let Some(tool) = program(&path)
        {
            tools.push((version, tool));
        }
    }
    tools
        .into_iter()
        .max()
        .map(|(_, tool)| tool)
        .ok_or_else(|| "MakeAppx.exe is missing from the Windows SDK".into())
}

/// MSIX needs a positive major version and four 16-bit numbers. Version 1
/// of the development identity carries the three numbers of the program.
/// BUILD-INFO.json also records the suffix, commit and target.
fn manifest(build: &Build) -> Result<String> {
    let arch = architecture(&build.target)?;
    let version = build.version.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.parse::<u16>().is_err()) {
        return Err(format!("invalid MSIX version {version}").into());
    }
    Ok(TEMPLATE
        .replace("@ARCH@", arch)
        .replace("@VERSION@", &format!("1.{version}")))
}

/// The 256-pixel image of the application's icon is already a PNG.
fn logo(ico: &[u8]) -> Result<&[u8]> {
    let header = ico.get(..6).ok_or("missing icon header")?;
    let count = u16::from_le_bytes([header[4], header[5]]);
    for entry in ico[6..].as_chunks::<16>().0.iter().take(usize::from(count)) {
        if entry[..2] == [0, 0] {
            let size = u32::from_le_bytes(entry[8..12].try_into()?) as usize;
            let at = u32::from_le_bytes(entry[12..].try_into()?) as usize;
            if let Some(image) = ico.get(at..).and_then(|rest| rest.get(..size))
                && image.starts_with(b"\x89PNG\r\n\x1a\n")
            {
                return Ok(image);
            }
        }
    }
    Err("Viareto.ico has no 256-pixel PNG".into())
}

fn verify(layout: &Path, unpacked: &Path) -> Result<usize> {
    let wanted = files(layout)?;
    for item in &wanted {
        if fs::read(layout.join(item))? != fs::read(unpacked.join(item))? {
            return Err(format!("MakeAppx changed {item}").into());
        }
    }
    // Only the SDK's block map and content types may be added. In
    // particular an unsigned development package has no signature.
    for item in files(unpacked)? {
        if !matches!(item.as_str(), "AppxBlockMap.xml" | "[Content_Types].xml")
            && wanted.binary_search(&item).is_err()
        {
            return Err(format!("unexpected file in the development MSIX: {item}").into());
        }
    }
    Ok(wanted.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::build;

    #[test]
    fn both_development_packages_have_their_own_unsigned_identity() {
        let mut sample = build("0.1.0-dev");
        assert!(manifest(&sample).is_err());
        for (target, arch) in [
            ("x86_64-pc-windows-msvc", "x64"),
            ("aarch64-pc-windows-msvc", "arm64"),
        ] {
            sample.target = target.into();
            let text = manifest(&sample).unwrap();
            assert!(text.contains(&format!("ProcessorArchitecture=\"{arch}\"")));
            for field in [
                r#"Name="Viareto.Development""#,
                r#"Publisher="CN=Viareto Development, OID.2.25.311729368913984317654407730594956997722=1""#,
                r#"Version="1.0.1.0""#,
                r#"Executable="viareto.exe""#,
                r#"uap10:RuntimeBehavior="packagedClassicApp""#,
                r#"uap10:TrustLevel="mediumIL""#,
                r#"<rescap:Capability Name="runFullTrust""#,
                r#"<Resource Language="ru-RU""#,
            ] {
                assert!(text.contains(field), "missing {field}");
            }
            assert!(text.contains(r#"<uap:Extension Category="windows.shareTarget">"#));
            assert_eq!(text.matches("<uap:DataFormat>").count(), 3);
            for format in ["WebLink", "Uri", "Text"] {
                assert!(text.contains(&format!("<uap:DataFormat>{format}</uap:DataFormat>")));
            }
            assert!(!text.contains("FileType"));
            assert!(!text.contains('@'));
        }
        sample.version = "1.20.300+42".into();
        assert!(
            manifest(&sample)
                .unwrap()
                .contains(r#"Version="1.1.20.300""#)
        );
        for invalid in ["1.2", "1.2.3.4", "1.2.65536", "1.2.x"] {
            sample.version = invalid.into();
            assert!(manifest(&sample).is_err());
        }
    }

    #[test]
    fn the_manifest_uses_the_desktop_icon() {
        let icon = include_bytes!("../../../apps/viareto/windows/Viareto.ico");
        let png = logo(icon).unwrap();
        assert_eq!(&png[16..24], &[0, 0, 1, 0, 0, 0, 1, 0]);
        for broken in [&icon[..5], &icon[..icon.len() - 1]] {
            assert!(logo(broken).is_err());
        }
        assert_eq!(TEMPLATE.matches(r"Assets\Viareto.png").count(), 3);
    }

    #[test]
    fn the_round_trip_checks_the_manifest_and_the_payload() {
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("layout");
        let found = root.path().join("unpacked");
        let names = [MANIFEST, "viareto.exe", "viareto-cli.exe", "About/NOTICE"];
        for dir in [&original, &found] {
            fs::create_dir_all(dir.join("About")).unwrap();
            for name in names {
                fs::write(dir.join(name), name).unwrap();
            }
        }
        assert_eq!(verify(&original, &found).unwrap(), names.len());
        for name in names {
            fs::write(found.join(name), "changed").unwrap();
            assert!(verify(&original, &found).is_err());
            fs::write(found.join(name), name).unwrap();
        }
        for metadata in ["AppxBlockMap.xml", "[Content_Types].xml"] {
            fs::write(found.join(metadata), "added by MakeAppx").unwrap();
        }
        assert_eq!(verify(&original, &found).unwrap(), names.len());
        for extra in ["extra.exe", "AppxSignature.p7x"] {
            fs::write(found.join(extra), "unexpected").unwrap();
            assert!(verify(&original, &found).is_err());
            fs::remove_file(found.join(extra)).unwrap();
        }
        fs::remove_file(found.join("viareto-cli.exe")).unwrap();
        assert!(verify(&original, &found).is_err());
    }
}
