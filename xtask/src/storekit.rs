//! The adapter for the App Store, for the edition that it sells. It is in Swift,
//! because StoreKit 2 has no other interface.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::{Result, run, shortcuts, target_folder};

const CODE: &str = "crates/platform-macos/store/Store.swift";
const MODULE: &str = "ViaretoStore";

/// Compiles it, and tells the build script of the application where it is.
pub fn adapter(root: &Path, architecture: &str, cargo: &mut Command) -> Result<()> {
    let dir = target_folder(root).join("storekit");
    fs::create_dir_all(&dir)?;
    let object = dir.join(format!("{architecture}.o"));
    let target = format!("{architecture}-apple-macosx{}", shortcuts::OLDEST);
    run(
        root,
        Command::new("xcrun")
            .args(["--sdk", "macosx", "swiftc", "-parse-as-library", "-O"])
            .args(["-whole-module-optimization", "-warnings-as-errors"])
            .args(["-module-name", MODULE, "-target", &target, "-emit-object"])
            .arg("-o")
            .arg(&object)
            .arg(CODE),
    )?;
    cargo.env("VIARETO_STORE_KIT", object);
    Ok(())
}
