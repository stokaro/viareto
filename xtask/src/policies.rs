//! The files for administrators in `release/policies`, and the table of the
//! policies in the documentation. All of them come from the command-line
//! program, so none can fall behind what Viareto reads.

use std::fs;
use std::path::Path;

use crate::{Result, cli};

/// The word for `viareto-cli policies --template`, and the file.
const FILES: [(&str, &str); 4] = [
    ("admx", "release/policies/viareto.admx"),
    ("adml", "release/policies/en-US/viareto.adml"),
    ("mobileconfig", "release/policies/viareto.mobileconfig"),
    ("json", "release/policies/viareto.json"),
];

const PAGE: &str = "docs/managed-settings.md";
const BEGIN: &str = "<!-- policies: written by cargo xtask policies-sync -->\n";
const END: &str = "<!-- /policies -->";

pub fn policies(root: &Path, write: bool) -> Result<()> {
    let print = |kind: &str| cli(root, &["policies", "--template", kind]);
    let mut wanted = Vec::with_capacity(FILES.len() + 1);
    for (kind, file) in FILES {
        wanted.push((file, print(kind)?));
    }
    let page = read(&root.join(PAGE))?;
    let (before, rest) = page
        .split_once(BEGIN)
        .ok_or_else(|| format!("{PAGE} has no line {BEGIN}"))?;
    let (_, after) = rest
        .split_once(END)
        .ok_or_else(|| format!("{PAGE} has no {END}"))?;
    let table = print("markdown")?;
    wanted.push((PAGE, format!("{before}{BEGIN}\n{table}\n{END}{after}")));
    let mut old = Vec::new();
    for (file, content) in wanted {
        let path = root.join(file);
        if read(&path).is_ok_and(|there| there == content) {
            continue;
        }
        if write {
            fs::create_dir_all(path.parent().ok_or("a file has no folder")?)?;
            fs::write(&path, content)?;
            println!("wrote {}", path.display());
        } else {
            old.push(file);
        }
    }
    match old.as_slice() {
        [] => Ok(()),
        old => Err(format!(
            "{} does not match crates/core/src/managed; run cargo xtask policies-sync",
            old.join(", ")
        )
        .into()),
    }
}

fn read(path: &Path) -> Result<String> {
    let content =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(content.replace("\r\n", "\n"))
}
