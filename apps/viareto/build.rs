//! Gives the program on Windows its manifest. WinUI finds its classes there,
//! and the messages of Windows their present look.

use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // The build script of the shell says where the file is. Without the files
    // of WinUI there is none, and the program works without windows.
    if let Ok(manifest) = env::var("DEP_VIARETO_WINDOWS_RUNTIME_MANIFEST") {
        println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
    }
}
