//! Shortcuts and the Focus filter for both Mac builds. They are in Swift,
//! because App Intents have no other interface.
//!
//! macOS does not ask the program what it offers. It reads a description that
//! a tool of Xcode makes from what the compiler has noted about the code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Result, run, target_folder};

/// The folder with the code.
pub const CODE: &str = "crates/platform-macos/shortcuts";
pub const PROGRAM: &str = "viareto-shortcuts";
/// The oldest macOS with App Intents.
pub const OLDEST: &str = "13.0";
const MODULE: &str = "ViaretoShortcuts";
/// The tool that makes the description. Only Xcode has it.
const DESCRIBER: &str = "appintentsmetadataprocessor";

/// The compiler notes the constants of the types that follow one of these.
const PROTOCOLS: [&str; 3] = ["AppEntity", "AppIntent", "DynamicOptionsProvider"];

/// Builds the program and its description into the folder `Contents` of the
/// extension.
pub fn build(root: &Path, architectures: &[&str], contents: &Path) -> Result<()> {
    compile(root, architectures, contents, None)
}

/// The sandboxed variant runs actions in the application. The same compiler
/// extracts their metadata and strings before Cargo links the Swift object.
pub fn hosted(root: &Path, architecture: &str, cargo: &mut Command) -> Result<PathBuf> {
    // Leave sandbox-build to Cargo. If we create it for the Swift input
    // first, Cargo will not mark it as a cache it can clean.
    let dir = target_folder(root).join("sandbox/hosted");
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    compile(root, &[architecture], &dir, Some(cargo))?;
    Ok(dir.join("Resources"))
}

fn compile(
    root: &Path,
    architectures: &[&str],
    contents: &Path,
    cargo: Option<&mut Command>,
) -> Result<()> {
    let hosted = cargo.is_some();
    let triple = |architecture: &str| format!("{architecture}-apple-macosx{OLDEST}");
    let describer = answer("xcrun", &["--find", DESCRIBER]).map_err(|error| {
        format!("the actions for Shortcuts need Xcode, not only its command line tools: {error}")
    })?;
    let toolchain = Path::new(&describer)
        .ancestors()
        .find(|folder| folder.extension().is_some_and(|name| name == "xctoolchain"))
        .ok_or_else(|| format!("{describer} is in no toolchain"))?
        .to_owned();
    let sdk = answer("xcrun", &["--sdk", "macosx", "--show-sdk-path"])?;
    let version = answer("xcodebuild", &["-version"])?;
    let version = version
        .lines()
        .find_map(|line| line.strip_prefix("Build version "))
        .ok_or("xcodebuild does not say its version")?;

    let work = if hosted {
        contents.to_owned()
    } else {
        target_folder(root).join("shortcuts")
    };
    fs::create_dir_all(&work)?;
    let protocols = work.join("protocols.json");
    fs::write(&protocols, format!("{PROTOCOLS:?}"))?;
    let mut sources = sources(root)?;
    if hosted {
        sources.retain(|file| !file.ends_with("Extension.swift"));
    }
    let notes = |architecture: &str| work.join(format!("{architecture}.swiftconstvalues"));
    let keys = work.join("strings");
    if keys.exists() {
        fs::remove_dir_all(&keys)?;
    }
    fs::create_dir_all(&keys)?;
    let mut built = Vec::new();
    for architecture in architectures {
        let program = work.join(format!("{PROGRAM}-{architecture}"));
        let mut compiler = Command::new("xcrun");
        compiler
            .args(["--sdk", "macosx", "swiftc", "-parse-as-library", "-O"])
            .args(["-whole-module-optimization", "-warnings-as-errors"])
            .args(["-module-name", MODULE, "-target", &triple(architecture)])
            .args(["-emit-localized-strings", "-emit-localized-strings-path"])
            .arg(&keys)
            .arg("-emit-const-values-path")
            .arg(notes(architecture))
            .args(["-Xfrontend", "-const-gather-protocols-file", "-Xfrontend"])
            .arg(&protocols);
        if hosted {
            compiler.args(["-D", "VIARETO_HOSTED", "-emit-object"]);
        } else {
            // An extension starts in a function of the system.
            compiler.args([
                "-application-extension",
                "-Xlinker",
                "-e",
                "-Xlinker",
                "_NSExtensionMain",
            ]);
        }
        run(root, compiler.arg("-o").arg(&program).args(&sources))?;
        built.push(program);
    }
    fs::create_dir_all(contents.join("Resources"))?;
    if let Some(command) = cargo {
        command.env("VIARETO_APP_INTENTS", &built[0]);
        command.env(
            "VIARETO_SWIFT_RUNTIME",
            toolchain.join("usr/lib/swift/macosx"),
        );
    } else {
        let program = contents.join("MacOS").join(PROGRAM);
        fs::create_dir_all(contents.join("MacOS"))?;
        run(
            root,
            Command::new("/usr/bin/lipo")
                .arg("-create")
                .args(&built)
                .arg("-output")
                .arg(&program),
        )?;
        run(root, Command::new("/usr/bin/strip").arg("-x").arg(&program))?;
    }

    // The notes are the same for each architecture.
    let architecture = architectures.first().ok_or("no architecture is named")?;
    let [source_list, note_list] = ["sources", "notes"].map(|name| work.join(name));
    let lines: Vec<String> = sources
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    fs::write(&source_list, lines.join("\n"))?;
    fs::write(&note_list, notes(architecture).display().to_string())?;
    run(
        root,
        Command::new(&describer)
            .arg("--output")
            .arg(contents.join("Resources"))
            .arg("--toolchain-dir")
            .arg(toolchain)
            .args(["--module-name", MODULE, "--sdk-root", &sdk])
            .args(["--xcode-version", version, "--platform-family", "macOS"])
            .args(["--deployment-target", OLDEST])
            .args(["--target-triple", &triple(architecture)])
            .arg("--source-file-list")
            .arg(&source_list)
            .arg("--swift-const-vals-list")
            .arg(&note_list)
            // The six summaries with editable fields are exported here.
            .arg("--stringsdata-file")
            .arg(keys.join("Shortcuts.stringsdata"))
            .arg("--force"),
    )?;
    let description = contents.join("Resources/Metadata.appintents/extract.actionsdata");
    if !description.is_file() {
        return Err(format!("{DESCRIBER} made no {}", description.display()).into());
    }
    crate::texts::apple::shortcuts(root, contents, &keys, hosted)
}

/// The files of the code. The tool finds them only by their whole paths.
pub fn sources(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root.join(CODE))? {
        let path = entry?.path();
        if path.extension().is_some_and(|name| name == "swift") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The first output of a program, without the end of the line.
fn answer(program: &str, arguments: &[&str]) -> Result<String> {
    let output = Command::new(program).args(arguments).output()?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{program}: {}", why.trim()).into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
