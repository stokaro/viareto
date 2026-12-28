//! Gives the program on Windows its icon, its description and its manifest.
//! WinUI finds its classes in the manifest, and the messages of Windows their
//! present look.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    describe("viareto", "Viareto", Some("windows/Viareto.ico"));
    // The build script of the shell says where the file is. Without the files
    // of WinUI there is none, and the program works without windows.
    if let Ok(manifest) = env::var("DEP_VIARETO_WINDOWS_RUNTIME_MANIFEST") {
        println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
        // The application tests that draw the translated windows use WinUI too.
        println!("cargo::rustc-link-arg-tests=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-tests=/MANIFESTINPUT:{manifest}");
    }
}
