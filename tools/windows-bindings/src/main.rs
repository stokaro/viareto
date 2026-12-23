//! Writes `crates/platform-windows/src/native/winui.rs`: the part of WinUI
//! that the Windows shell uses, as Rust.
//!
//! WinUI has thousands of classes, and all of them make a file of 12 MB. So
//! the tool reads the sources of the shell first and takes only the classes
//! they name and the members they call. `types.txt` has the classes it may
//! take: a name such as `Button` is then not mistaken for another one.
//!
//! Run it after `cargo xtask windows-runtime`, which brings the metadata, and
//! whenever the shell uses something new of WinUI.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::panic;
use std::path::{Path, PathBuf};

use regex::Regex;

/// The interfaces that the shell implements.
const IMPLEMENTED: [&str; 2] = [
    "Microsoft.UI.Xaml.IApplicationOverrides",
    "Microsoft.UI.Xaml.Markup.IXamlMetadataProvider",
];
const BINDINGS: &str = "winui.rs";

fn main() -> Result<(), Box<dyn Error>> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = here.ancestors().nth(2).ok_or("no repository")?;
    let metadata = root.join("target/windows-runtime/metadata");
    if !metadata.is_dir() {
        return Err("run cargo xtask windows-runtime first".into());
    }
    let sources = root.join("crates/platform-windows/src");
    let output = sources.join("native").join(BINDINGS);
    let work = here.join("target/work");
    fs::create_dir_all(&work)?;

    let known = known(&fs::read_to_string(here.join("types.txt"))?)?;
    let everything = work.join("everything.rs");
    let filter = work.join("types.txt");
    fs::write(&filter, known.join("\n"))?;
    generate(&metadata, &filter, &everything)?;
    let everything = Everything::read(&fs::read_to_string(&everything)?)?;

    let mut code = String::new();
    collect(&sources, &mut code)?;
    let used = Used::read(&code)?;
    let mut plain = BTreeSet::new();
    loop {
        let lines = select(&known, &everything, &used, &plain);
        fs::write(&filter, lines.join("\n"))?;
        match generate(&metadata, &filter, &output) {
            Ok(()) => {
                println!("{} types in {}", lines.len(), output.display());
                return Ok(());
            }
            // A method can have the name that a property would have.
            Err(error) => {
                let member = Regex::new(r"(\w+)(?:::|\.)put_(\w+)")?;
                let found = member.captures(&error).ok_or(error.as_str())?;
                if !plain.insert((found[1].to_owned(), format!("Set{}", &found[2]))) {
                    return Err(error.into());
                }
            }
        }
    }
}

fn generate(metadata: &Path, filter: &Path, output: &Path) -> Result<(), String> {
    let (metadata, filter, output) = (text(metadata), text(filter), text(output));
    let run = move || {
        let mut builder = windows_bindgen::builder();
        builder.input(&metadata).input_default().output(&output);
        builder.filter_file(&filter).full();
        for name in IMPLEMENTED {
            builder.implement(name);
        }
        builder.write();
    };
    let quiet = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let result = panic::catch_unwind(run);
    panic::set_hook(quiet);
    result.map_err(|error| match error.downcast::<String>() {
        Ok(text) => *text,
        Err(_) => "the generator failed".to_owned(),
    })
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The full names in a list with lines like `Namespace.{First, Second}`.
fn known(list: &str) -> Result<Vec<String>, regex::Error> {
    let mut names = Vec::new();
    for group in Regex::new(r"([\w.]+)\.\{([^}]*)\}")?.captures_iter(list) {
        let members = group[2].split(',').map(str::trim);
        let members = members.filter(|name| !name.is_empty());
        names.extend(members.map(|name| format!("{}.{name}", &group[1])));
    }
    Ok(names)
}

fn collect(folder: &Path, code: &mut String) -> std::io::Result<()> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(folder)? {
        paths.push(entry?.path());
    }
    for path in paths {
        if path.is_dir() {
            collect(&path, code)?;
        } else if !path.ends_with(BINDINGS) {
            code.push_str(&fs::read_to_string(path)?);
            code.push('\n');
        }
    }
    Ok(())
}

/// What the bindings to all known types have.
struct Everything {
    members: BTreeMap<String, BTreeSet<String>>,
    /// The type that a member gives.
    gives: BTreeMap<String, Vec<(String, String)>>,
    classes: BTreeSet<String>,
}

impl Everything {
    fn read(code: &str) -> Result<Everything, regex::Error> {
        let mut all = Everything {
            members: BTreeMap::new(),
            gives: BTreeMap::new(),
            classes: BTreeSet::new(),
        };
        let member = Regex::new(r"(?m)^    pub fn (\w+)")?;
        let given = Regex::new(r"(?m)^    pub fn (\w+)[^{]*?-> windows_core::Result<(\w+)>")?;
        let block = Regex::new(r"(?ms)^impl (\w+) \{\n(.*?)^\}")?;
        for found in block.captures_iter(code) {
            let (name, body) = (found[1].to_owned(), &found[2]);
            let members = member.captures_iter(body).map(|found| found[1].to_owned());
            all.members.entry(name.clone()).or_default().extend(members);
            let gives = given.captures_iter(body);
            let gives = gives.map(|found| (found[1].to_owned(), found[2].to_owned()));
            all.gives.entry(name).or_default().extend(gives);
        }
        let class = r"RuntimeName for (\w+) |required_hierarchy!\(\s*(\w+)|define_class!\(\s*(\w+)";
        for found in Regex::new(class)?.captures_iter(code) {
            let name = found.iter().skip(1).flatten().next();
            all.classes
                .extend(name.map(|name| name.as_str().to_owned()));
        }
        Ok(all)
    }
}

/// What the sources of the shell use.
struct Used {
    calls: BTreeSet<String>,
    made: BTreeSet<String>,
    words: BTreeSet<String>,
}

impl Used {
    fn read(code: &str) -> Result<Used, regex::Error> {
        let all = |pattern: &str| -> Result<BTreeSet<String>, regex::Error> {
            let found = Regex::new(pattern)?;
            let found = found.captures_iter(code).map(|found| found[1].to_owned());
            Ok(found.collect())
        };
        Ok(Used {
            calls: all(r"(?:\.|::)([A-Z]\w*)\s*\(")?,
            made: all(r"\b([A-Z]\w+)::(?:new|compose)\b")?,
            words: all(r"\b([A-Z]\w+)\b")?,
        })
    }
}

/// The lines of the filter for the generator.
fn select(
    known: &[String],
    all: &Everything,
    used: &Used,
    plain: &BTreeSet<(String, String)>,
) -> Vec<String> {
    // The type that a called member gives is used, though nobody names it.
    let mut words = used.words.clone();
    loop {
        let gives = words.iter().filter_map(|word| all.gives.get(word));
        let called = gives.flatten().filter(|(name, _)| used.calls.contains(name));
        let more: BTreeSet<String> = called.map(|(_, given)| given.clone()).collect();
        let before = words.len();
        words.extend(more);
        if words.len() == before {
            break;
        }
    }
    let nothing = BTreeSet::new();
    let mut lines = Vec::new();
    for name in known {
        let short = name.rsplit('.').next().unwrap_or(name);
        if !words.contains(short) {
            continue;
        }
        let members = all.members.get(short).unwrap_or(&nothing);
        // Enumerations, structures, delegates and interfaces are taken whole.
        let is_whole = ["IXaml", "IApp"].iter().any(|start| short.starts_with(start))
            || ["Callback", "Handler"].iter().any(|end| short.ends_with(end));
        if members.is_empty() || !all.classes.contains(short) || is_whole {
            lines.push(name.clone());
            continue;
        }
        let mut wanted = BTreeSet::new();
        for member in members.intersection(&used.calls) {
            let property = member.strip_prefix("Set");
            let property = property.filter(|property| members.contains(*property));
            let is_plain = plain.contains(&(short.to_owned(), member.clone()));
            wanted.insert(match property {
                Some(property) if !is_plain => format!("put_{property}"),
                _ if members.contains(&format!("Set{member}")) => format!("get_{member}"),
                _ => member.clone(),
            });
        }
        if used.made.contains(short) {
            wanted.insert("CreateInstance".to_owned());
        }
        let wanted: Vec<String> = wanted.into_iter().collect();
        lines.push(format!("{name}::{{{}}}", wanted.join(", ")));
    }
    lines
}
