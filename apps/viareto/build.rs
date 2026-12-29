//! Links the Plasma shell's QML and gives the program on Windows its icon,
//! description and manifest.
//! WinUI finds its classes in the manifest, and the messages of Windows their
//! present look.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A Mac bundle can follow a plain build in the same target directory.
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    // CXX-Qt's initialization archives refer to one another. Its linker
    // option applies to the shell's own tests only, so repeat it here.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") && cfg!(feature = "plasma") {
        println!("cargo::rustc-link-arg=-fuse-ld=lld");
    }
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
