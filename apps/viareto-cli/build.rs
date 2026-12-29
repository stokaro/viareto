//! Gives the program on Windows its description.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A Mac bundle can follow a plain build in the same target directory.
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    describe("viareto-cli", "Viareto on the command line", None);
}
