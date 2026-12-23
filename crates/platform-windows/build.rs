//! Puts the files of WinUI beside the programs and the tests.
//!
//! `cargo xtask windows-runtime` brings them. Without them everything still
//! compiles, and the windows say what is missing when they start.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if let Err(error) = stage() {
        println!("cargo::warning=the files of WinUI are not beside the program: {error}");
    }
}

fn stage() -> io::Result<()> {
    let missing = |what: &str| io::Error::other(format!("no {what}"));
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or_else(|| missing("OUT_DIR"))?);
    // The folder of the profile has `build`, with this one somewhere below.
    let mut above = out.ancestors();
    let build = above.find(|folder| folder.ends_with("build"));
    let profile = build.and_then(Path::parent);
    let profile = profile.ok_or_else(|| missing("folder of a profile"))?;
    let runtime = profile
        .ancestors()
        .map(|folder| folder.join("windows-runtime"))
        .find(|folder| folder.is_dir())
        .ok_or_else(|| missing("target/windows-runtime, run cargo xtask windows-runtime"))?;
    let architecture = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        _ => "x64",
    };
    let files = runtime.join(architecture);
    println!(
        "cargo::rerun-if-changed={}",
        files.join("version").display()
    );
    place(&files, profile)?;
    // Cargo builds a test somewhere else, so it has to find its way here.
    println!("cargo::rustc-env=VIARETO_PROGRAMS={}", profile.display());
    let manifest = runtime.join("viareto.manifest");
    println!("cargo::rerun-if-changed={}", manifest.display());
    println!("cargo::metadata=manifest={}", manifest.display());
    println!("cargo::rustc-link-arg-tests=/MANIFEST:EMBED");
    println!(
        "cargo::rustc-link-arg-tests=/MANIFESTINPUT:{}",
        manifest.display()
    );
    Ok(())
}

/// Links the files, because they are 60 MB. A copy does where that is not
/// possible.
fn place(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            place(&entry.path(), &target)?;
        } else if entry.file_name() != "version" {
            if target.exists() {
                fs::remove_file(&target)?;
            }
            if fs::hard_link(entry.path(), &target).is_err() {
                fs::copy(entry.path(), &target)?;
            }
        }
    }
    Ok(())
}
