//! The Intel system tests need a code identity for app-scoped bookmarks.

use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if cfg!(feature = "mac-app-sandbox")
        && env::var("TARGET").as_deref() == Ok("x86_64-apple-darwin")
    {
        // Cargo's link-arg-tests selects integration tests and misses the
        // unit tests in this library. Use the package-local linker option.
        // This crate ships no executables. The linker already gives Apple
        // silicon executables an ad hoc signature.
        println!("cargo::rustc-link-arg=-Wl,-adhoc_codesign");
    }
}
