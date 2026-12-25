//! The Windows App SDK runtime, which draws the windows on Windows.
//!
//! WinUI is not a part of Windows. Viareto carries it beside the program, so
//! that nothing has to be installed and an update of another application
//! changes nothing. This command brings the files from the package that
//! Microsoft publishes, takes the ones Viareto needs, and writes the
//! application manifest that tells Windows which file has which class.
//!
//! The build script of `viareto-platform-windows` puts the result beside the
//! programs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest as _, Sha256};

use crate::{Options, Result, run, target_folder};

const PACKAGE: &str = "microsoft.windowsappsdk.runtime";
const VERSION: &str = "2.7.2";
const SHA256: &str = "635593bfb285050f72806e50fe2d0d29a2a4371bc89348c446df49dde91ad4a2";

/// Raise it when the same package has to be unpacked in another way.
const LAYOUT: u32 = 1;

/// What the windows need. The package also has models for speech and
/// pictures, widgets, a search index and the texts in ninety languages, which
/// are two thirds of its size. Viareto speaks English only, so far.
const FILES: &[&str] = &[
    "CoreMessagingXP.dll",
    "dcompi.dll",
    "dwmcorei.dll",
    "DwmSceneI.dll",
    "DWriteCore.dll",
    "marshal.dll",
    "Microsoft.DirectManipulation.dll",
    "Microsoft.Graphics.Display.dll",
    "Microsoft.InputStateManager.dll",
    "Microsoft.Internal.FrameworkUdk.dll",
    "Microsoft.UI.Composition.OSSupport.dll",
    "Microsoft.UI.dll",
    "Microsoft.UI.Input.dll",
    "Microsoft.UI.pri",
    "Microsoft.UI.Windowing.Core.dll",
    "Microsoft.UI.Windowing.dll",
    "Microsoft.UI.Xaml.Controls.dll",
    "Microsoft.UI.Xaml.Controls.pri",
    "Microsoft.ui.xaml.dll",
    "Microsoft.UI.Xaml.Internal.dll",
    "Microsoft.UI.Xaml.Phone.dll",
    "Microsoft.ui.xaml.resources.19h1.dll",
    "Microsoft.ui.xaml.resources.common.dll",
    "Microsoft.Windows.ApplicationModel.Resources.dll",
    "Microsoft.WindowsAppRuntime.dll",
    "Microsoft.WindowsAppRuntime.pri",
    "MRM.dll",
    "resources.pri",
    "WinUIEdit.dll",
    "wuceffectsi.dll",
    "en-us/Microsoft.ui.xaml.dll.mui",
    "en-us/Microsoft.UI.Xaml.Phone.dll.mui",
    "Microsoft.UI.Xaml/Assets/NoiseAsset_256x256_PNG.png",
];

/// The metadata for `tools/windows-bindings`.
const METADATA: &[&str] = &[
    "Microsoft.Foundation.winmd",
    "Microsoft.Graphics.winmd",
    "Microsoft.UI.Text.winmd",
    "Microsoft.UI.winmd",
    "Microsoft.UI.Xaml.winmd",
    "Microsoft.Windows.ApplicationModel.Resources.winmd",
    "Microsoft.Windows.Foundation.winmd",
];

/// Microsoft's name for the architecture of a target.
pub fn architecture(target: &str) -> Result<&'static str> {
    match target {
        "x86_64-pc-windows-msvc" => Ok("x64"),
        "aarch64-pc-windows-msvc" => Ok("arm64"),
        other => Err(format!("WinUI does not run on {other}").into()),
    }
}

/// Where the files for an architecture are, and [`MARKER`] beside them.
pub fn folder(root: &Path, architecture: &str) -> PathBuf {
    target_folder(root)
        .join("windows-runtime")
        .join(architecture)
}

/// The file that says which version the others have.
pub const MARKER: &str = "version";

pub fn runtime(root: &Path, options: &Options) -> Result<()> {
    let architecture = match options.target.as_deref() {
        Some(target) => architecture(target)?,
        None if cfg!(target_arch = "aarch64") => "arm64",
        None => "x64",
    };
    let staged = folder(root, architecture);
    let folder = target_folder(root).join("windows-runtime");
    let marker = staged.join(MARKER);
    let version = format!("{VERSION}+{LAYOUT}");
    if fs::read_to_string(&marker).is_ok_and(|found| found == version) {
        println!("{} is up to date", staged.display());
        return Ok(());
    }
    // Everything goes to a folder of its own first, so that a broken download
    // leaves nothing behind that looks complete.
    let work = folder.join("work");
    for old in [&work, &staged] {
        if old.exists() {
            fs::remove_dir_all(old)?;
        }
    }
    fs::create_dir_all(&work)?;
    let package = work.join("package.zip");
    download(root, PACKAGE, VERSION, SHA256, &package)?;
    let inner = format!("tools/MSIX/win10-{architecture}/Microsoft.WindowsAppRuntime.2.msix");
    unpack(
        root,
        &package,
        &work,
        &[&inner, "license.txt", "NOTICE.txt"],
    )?;
    let content = work.join("content");
    fs::create_dir_all(&content)?;
    let mut wanted = vec!["AppxManifest.xml"];
    wanted.extend(FILES);
    wanted.extend(METADATA);
    unpack(root, &work.join(&inner), &content, &wanted)?;

    let ready = work.join("ready");
    for name in FILES {
        copy(&content.join(name), &ready.join(name))?;
    }
    // The terms of Microsoft go with the files.
    copy(
        &work.join("license.txt"),
        &ready.join("windows-app-sdk-license.txt"),
    )?;
    copy(
        &work.join("NOTICE.txt"),
        &ready.join("windows-app-sdk-notice.txt"),
    )?;
    for name in METADATA {
        copy(&content.join(name), &folder.join("metadata").join(name))?;
    }
    let classes = fs::read_to_string(content.join("AppxManifest.xml"))?;
    fs::write(folder.join("viareto.manifest"), manifest(&classes)?)?;
    fs::write(ready.join(MARKER), version)?;
    fs::rename(&ready, &staged)?;
    fs::remove_dir_all(&work)?;
    println!("{}", staged.display());
    Ok(())
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::copy(from, to).map_err(|error| format!("{}: {error}", from.display()))?;
    Ok(())
}

/// Windows and macOS both have these two programs.
pub fn system_program(name: &str) -> PathBuf {
    match std::env::var_os("SystemRoot") {
        // The shell on a build machine may have another `tar` first, which
        // cannot read the format.
        Some(windows) => Path::new(&windows).join("System32").join(name),
        None => PathBuf::from(name),
    }
}

/// Brings a package from nuget.org and compares its checksum.
pub fn download(root: &Path, name: &str, version: &str, sha256: &str, to: &Path) -> Result<()> {
    let link =
        format!("https://api.nuget.org/v3-flatcontainer/{name}/{version}/{name}.{version}.nupkg");
    fetch(root, &link, sha256, to)
}

/// Brings a file and compares its checksum.
pub fn fetch(root: &Path, link: &str, sha256: &str, to: &Path) -> Result<()> {
    run(
        root,
        Command::new(system_program("curl"))
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--retry", "5", "--proto", "=https", "--output"])
            .arg(to)
            .arg(link),
    )?;
    let hash = Sha256::digest(fs::read(to)?);
    let found: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    if found == sha256 {
        Ok(())
    } else {
        Err(format!("{link} has the checksum {found}, not {sha256}").into())
    }
}

/// Unpacks these files, or everything when none is named.
pub fn unpack(root: &Path, archive: &Path, into: &Path, files: &[&str]) -> Result<()> {
    run(
        root,
        Command::new(system_program("tar"))
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(into)
            .args(files),
    )
}

/// The application manifest, with the classes of the files that come along.
/// `package` is the manifest of Microsoft's package, which names all of them.
fn manifest(package: &str) -> Result<String> {
    let mut classes = String::new();
    for server in between(package, "<InProcessServer>", "</InProcessServer>") {
        let path = between(server, "<Path>", "</Path>");
        let path = path.first().ok_or("a server without a file")?;
        if !FILES.iter().any(|name| name.eq_ignore_ascii_case(path)) {
            continue;
        }
        classes.push_str(&format!("  <asmv3:file name=\"{path}\">\n"));
        for class in between(server, "ActivatableClassId=\"", "\"") {
            classes.push_str(&format!(
                "    <winrtv1:activatableClass name=\"{class}\" threadingModel=\"both\"/>\n"
            ));
        }
        classes.push_str("  </asmv3:file>\n");
    }
    if !classes.contains("\"Microsoft.UI.Xaml.Application\"") {
        return Err("the package does not say where the windows are".into());
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3" xmlns:winrtv1="urn:schemas-microsoft-com:winrt.v1">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <maxversiontested Id="10.0.26100.0"/>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </asmv3:windowsSettings>
  </asmv3:application>
{classes}</assembly>
"#
    ))
}

/// The parts of a text between two marks.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    let parts = text.split(start).skip(1);
    parts
        .filter_map(|part| Some(part.split_once(end)?.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_has_the_classes_of_the_files_that_come_along() {
        let package = r#"
            <InProcessServer>
              <Path>Microsoft.UI.Xaml.dll</Path>
              <ActivatableClass ActivatableClassId="Microsoft.UI.Xaml.Application" ThreadingModel="both" />
              <!-- one more -->
              <ActivatableClass ActivatableClassId="Microsoft.UI.Xaml.Window" ThreadingModel="both" />
            </InProcessServer>
            <InProcessServer>
              <Path>Microsoft.Windows.Widgets.dll</Path>
              <ActivatableClass ActivatableClassId="Microsoft.Windows.Widgets.Widget" ThreadingModel="both" />
            </InProcessServer>"#;
        let manifest = manifest(package).unwrap();
        assert!(manifest.contains(r#"name="Microsoft.UI.Xaml.Window""#));
        assert!(!manifest.contains("Widget"));
        assert!(manifest.contains("{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"));
        assert!(super::manifest("<Package/>").is_err());
    }
}
