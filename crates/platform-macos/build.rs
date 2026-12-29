//! Relink the Share extension if a bundle follows a plain Cargo build.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
}
