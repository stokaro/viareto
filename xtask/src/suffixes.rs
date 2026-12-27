//! The list of the endings under which people register names.
//!
//! The Public Suffix List has two parts: the endings of the registries, and
//! domains of companies whose customers get names below them. A site is the
//! same one under `com` and `co.uk`, but not under `github.io`, so only the
//! first part is in the core, without its comments.

use std::fs;
use std::path::Path;

use crate::Result;

const SOURCE: &str = "https://publicsuffix.org/list/public_suffix_list.dat";
const DOWNLOAD: &str = "target/public_suffix_list.dat";
const LIST: &str = "crates/core/data/public_suffix_list.dat";

/// Makes the list of the core from the downloaded one.
pub fn sync(root: &Path) -> Result<()> {
    let from = root.join(DOWNLOAD);
    let whole = fs::read_to_string(&from)
        .map_err(|error| format!("{DOWNLOAD}: {error}; get it with curl -o {DOWNLOAD} {SOURCE}"))?;
    let list = shorten(&whole)?;
    fs::write(root.join(LIST), &list)?;
    println!("wrote {LIST} with {} endings", endings(&list).count());
    Ok(())
}

fn endings(list: &str) -> impl Iterator<Item = &str> {
    let lines = list.lines().map(str::trim);
    lines.filter(|line| !line.is_empty() && !line.starts_with("//"))
}

fn shorten(whole: &str) -> Result<String> {
    let about = |name: &str| {
        let start = format!("// {name}: ");
        let line = whole.lines().find(|line| line.starts_with(&start));
        line.ok_or_else(|| format!("the list has no {name}"))
    };
    let (_, rest) = whole
        .split_once("// ===BEGIN ICANN DOMAINS===")
        .ok_or("the list has no part of the registries")?;
    let (registries, _) = rest
        .split_once("// ===END ICANN DOMAINS===")
        .ok_or("the part of the registries has no end")?;
    let mut list = format!(
        "// This Source Code Form is subject to the terms of the Mozilla Public\n\
         // License, v. 2.0. If a copy of the MPL was not distributed with this\n\
         // file, You can obtain one at https://mozilla.org/MPL/2.0/.\n\
         //\n\
         // The part of the registries from the Public Suffix List, without its\n\
         // comments. `cargo xtask suffixes-sync` makes it from\n\
         // {SOURCE}\n\
         //\n\
         {}\n{}\n\n",
        about("VERSION")?,
        about("COMMIT")?
    );
    for ending in endings(registries) {
        list.push_str(ending);
        list.push('\n');
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_endings_of_the_registries_stay() {
        let whole = "// VERSION: 1\n// COMMIT: abc\n\n// ===BEGIN ICANN DOMAINS===\n\n\
                     // uk : https://example\nuk\nco.uk\n\n*.ck\n!www.ck\n\n\
                     // ===END ICANN DOMAINS===\n// ===BEGIN PRIVATE DOMAINS===\ngithub.io\n";
        let list = shorten(whole).unwrap();
        assert!(list.contains("// VERSION: 1\n// COMMIT: abc\n"));
        let all: Vec<&str> = endings(&list).collect();
        assert_eq!(all, ["uk", "co.uk", "*.ck", "!www.ck"]);
        assert!(shorten("uk\n").is_err());
    }
}
