//! Launch Services can start a bundle by path in a temporary directory
//! and still leave it out of a lookup by identifier.

use std::io;
use std::path::Path;

/// Only for the tests that register an application. Prefer Cargo's own
/// scratch space, even with a temporary checkout and an external target.
pub(crate) fn folder() -> io::Result<tempfile::TempDir> {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).canonicalize()?;
    let temporary = std::env::temp_dir().canonicalize()?;
    let hidden = |path: &Path| path.starts_with("/private/tmp") || path.starts_with(&temporary);
    if !hidden(&scratch) {
        return tempfile::tempdir_in(scratch);
    }

    // Both crates are two levels below the workspace root. Never put a
    // test browser among the user's applications or change the default.
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    if !hidden(&checkout) {
        let target = checkout.join("target");
        std::fs::create_dir_all(&target)?;
        let target = target.canonicalize()?;
        if !hidden(&target) {
            return tempfile::tempdir_in(target);
        }
    }
    Err(io::Error::other(
        "macOS needs a checkout or Cargo build directory outside the temporary directory to find a registered test application",
    ))
}
