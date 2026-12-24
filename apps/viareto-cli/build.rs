//! Gives the program on Windows its description.

include!("../../release/windows/resource.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    describe("viareto-cli", "Viareto on the command line", None);
}
