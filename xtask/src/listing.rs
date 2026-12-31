//! The page of Viareto in the Mac App Store. `release/mac-app-store` has the
//! texts and the pictures, and the owner copies them into App Store Connect.
//!
//! The check finds what the form would refuse and what App Review does not
//! like: a text that is too long, a price, another platform, a name of somebody
//! else among the keywords, a picture of the wrong size.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Result, cargo_command, read, run, target_folder};

const FOLDER: &str = "release/mac-app-store";
/// The languages of the application, as App Store Connect names them, and the
/// name in the application.
const LANGUAGES: [(&str, &str); 2] = [("en-US", "en"), ("ru", "ru")];
const PRODUCTS: [&str; 2] = ["com.stokaro.viareto.full", "com.stokaro.viareto.trial"];
/// <https://developer.apple.com/help/app-store-connect/reference/app-information/screenshot-specifications/>
const SIZES: [(u32, u32); 4] = [(1280, 800), (1440, 900), (2560, 1600), (2880, 1800)];
/// The page is about the application for the Mac.
const PLATFORMS: [&str; 6] = [
    "Windows",
    "Linux",
    "Android",
    "iPhone",
    "iPad",
    "Google Play",
];
/// Apple refuses names of others among the keywords.
const NAMES: [&str; 12] = [
    "safari", "chrome", "firefox", "edge", "brave", "opera", "vivaldi", "arc", "velja", "choosy",
    "openin", "finicky",
];

pub fn check(root: &Path) -> Result<()> {
    let folder = root.join(FOLDER);
    let mut found = Vec::new();
    let notes = fs::read_to_string(folder.join("review-notes.txt"))?;
    if notes.trim().len() > 4000 {
        found.push(format!(
            "review-notes.txt has {} bytes of 4000",
            notes.trim().len()
        ));
    }
    found.extend(labels(&notes, &english(root)?));
    let mut pictures = Vec::new();
    for (language, _) in LANGUAGES {
        let at = folder.join(language);
        let read = |name: &str| fs::read_to_string(at.join(name));
        for (name, least, most) in [
            ("name.txt", 2, 30),
            ("subtitle.txt", 1, 30),
            ("promotional.txt", 1, 170),
            ("description.txt", 1, 4000),
        ] {
            let text = read(name)?;
            let of = |why: String| format!("{language}/{name}: {why}");
            found.extend(length(text.trim(), least, most).map(of));
            found.extend(words(&text).into_iter().map(of));
        }
        let of = |why: String| format!("{language}: {why}");
        found.extend(keywords(read("keywords.txt")?.trim()).into_iter().map(of));
        found.extend(products(&read("products.txt")?).into_iter().map(of));
        let captions = pairs(&read("pictures.txt")?);
        let names: Vec<String> = captions.iter().map(|(name, _)| name.clone()).collect();
        for (number, name) in names.iter().enumerate() {
            let file = at.join(picture(number, name));
            match fs::read(&file) {
                Ok(png) => found.extend(refused(&png).map(|why| of(format!("{name}: {why}")))),
                Err(error) => found.push(of(format!("{}: {error}", file.display()))),
            }
        }
        if names.is_empty() || names.len() > 10 {
            found.push(of(format!(
                "{} pictures, the store takes 1 to 10",
                names.len()
            )));
        }
        pictures.push(names);
    }
    if pictures.windows(2).any(|two| two[0] != two[1]) {
        found.push("the languages have different pictures".to_owned());
    }
    if found.is_empty() {
        println!("The page for the Mac App Store fits.");
        return Ok(());
    }
    Err(format!("{FOLDER}:\n  {}", found.join("\n  ")).into())
}

/// The texts of the application in English, with the names of the products.
fn english(root: &Path) -> Result<String> {
    let mut all = fs::read_to_string(root.join(FOLDER).join("en-US/products.txt"))?;
    for file in fs::read_dir(root.join("crates/core/messages/en"))? {
        all += &fs::read_to_string(file?.path())?;
    }
    Ok(all)
}

/// Somebody at Apple looks for the words in quotation marks on the screen.
fn labels(notes: &str, texts: &str) -> Vec<String> {
    let quoted = notes.split('"').skip(1).step_by(2);
    quoted
        // The command in the script.
        .filter(|label| *label != "$@")
        .filter(|label| {
            let label = label
                .replace("...", "…")
                .replace("Google Chrome", "{ $browsers }");
            !texts.contains(&label)
        })
        .map(|label| format!("review-notes.txt: nothing is called {label:?}"))
        .collect()
}

/// Photographs the windows and puts them on the pages. The store shows them
/// large, so take them on a screen with two pixels for each point.
pub fn pictures(root: &Path) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("only macOS can draw these windows".into());
    }
    let work = target_folder(root).join("listing");
    if work.exists() {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir_all(&work)?;
    let page = work.join("page");
    run(
        root,
        Command::new("xcrun")
            .args([
                "swiftc",
                "-warnings-as-errors",
                "xtask/src/listing.swift",
                "-o",
            ])
            .arg(&page),
    )?;
    for (language, tag) in LANGUAGES {
        let windows = work.join(tag);
        let said = read(
            cargo_command()
                .current_dir(root)
                .args(["test", "--locked", "--all-features", "-p", "viareto"])
                .args(["--test", "windows", "--", "listing", tag])
                .arg(&windows),
        )?;
        let scale = said
            .lines()
            .find_map(|line| line.strip_prefix("scale "))
            .ok_or("the test does not say the scale of the screen")?;
        let to = root.join(FOLDER).join(language);
        for (number, (name, caption)) in pairs(&fs::read_to_string(to.join("pictures.txt"))?)
            .iter()
            .enumerate()
        {
            run(
                root,
                Command::new(&page)
                    .arg(windows.join(format!("macos-{name}-light.png")))
                    .arg(scale)
                    .arg(caption)
                    .arg(to.join(picture(number, name))),
            )?;
        }
    }
    check(root)
}

/// The store shows them in the order of their names.
fn picture(number: usize, name: &str) -> PathBuf {
    format!("{}-{name}.png", number + 1).into()
}

/// The lines `key = value`.
fn pairs(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .collect()
}

fn length(text: &str, least: usize, most: usize) -> Option<String> {
    let count = text.chars().count();
    (!(least..=most).contains(&count)).then(|| format!("{count} characters of {most}"))
}

/// A price belongs to the store, which writes it in the money of the reader.
fn words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(sign) = text.chars().find(|sign| "$€£¥₽".contains(*sign)) {
        found.push(format!("a price with {sign}"));
    }
    for name in PLATFORMS {
        if text.contains(name) {
            found.push(format!("another platform, {name}"));
        }
    }
    if text.contains("Velja") {
        found.push("the name of another application".to_owned());
    }
    found
}

fn keywords(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    if text.len() > 100 {
        found.push(format!("the keywords have {} bytes of 100", text.len()));
    }
    let mut seen = BTreeSet::new();
    for word in text.split(',') {
        if word.trim() != word || word.chars().count() < 3 {
            found.push(format!("the keyword {word:?} has a space or is too short"));
        }
        if !seen.insert(word.to_lowercase()) {
            found.push(format!("the keyword {word:?} is there twice"));
        }
        if NAMES.contains(&word.to_lowercase().as_str()) || word.eq_ignore_ascii_case("viareto") {
            found.push(format!("the keyword {word:?} is a name"));
        }
    }
    found
}

fn products(text: &str) -> Vec<String> {
    let lines = pairs(text);
    let mut found = Vec::new();
    if !lines.iter().map(|(id, _)| id.as_str()).eq(PRODUCTS) {
        found.push(format!("the products are {}", PRODUCTS.join(" and ")));
    }
    for (id, words) in lines {
        let Some((name, about)) = words.split_once(" | ") else {
            found.push(format!("{id} has no description"));
            continue;
        };
        found.extend(length(name, 2, 30).map(|why| format!("the name of {id}: {why}")));
        found.extend(length(about, 1, 45).map(|why| format!("the text of {id}: {why}")));
    }
    found
}

/// Reads the head of a PNG file.
fn refused(png: &[u8]) -> Option<String> {
    let head = png.get(..26)?;
    if !head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("no PNG file".to_owned());
    }
    let number =
        |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let size = (number(16), number(20));
    if !SIZES.contains(&size) {
        return Some(format!("{} × {} is no size for a Mac", size.0, size.1));
    }
    // 4 and 6 have an alpha channel. 3 has a palette, which can have one.
    (head[25] != 2).then(|| "not plain RGB, the store takes no transparency".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_in_the_repository_fits() {
        check(&crate::workspace_root().unwrap()).unwrap();
    }

    #[test]
    fn what_the_store_refuses_is_found() {
        assert_eq!(length("Viareto", 2, 30), None);
        assert!(length(&"я".repeat(31), 2, 30).unwrap().contains("31"));
        assert!(length(&"я".repeat(30), 2, 30).is_none());
        assert_eq!(words("Only $5 on Windows, better than Velja").len(), 3);
        assert!(words("One purchase, no subscription").is_empty());
        assert!(keywords("browser,link").is_empty());
        for wrong in ["browser, link", "ab", "link,Link", "chrome", "Viareto"] {
            assert_eq!(keywords(wrong).len(), 1, "{wrong}");
        }
        // Two bytes for each letter.
        assert_eq!(keywords(&"я".repeat(51)).len(), 1);
        assert!(!products("com.stokaro.viareto.full = Full").is_empty());
    }

    #[test]
    fn the_notes_name_only_what_is_on_the_screen() {
        let texts = "allow = Allow { $browsers }…\nask = Ask Every Time";
        let notes = r#"Press "Allow Google Chrome...", then "Ask Every Time". It runs "$@"."#;
        assert!(labels(notes, texts).is_empty());
        assert_eq!(labels(r#"Press "Stop"."#, texts).len(), 1);
    }

    #[test]
    fn a_picture_needs_an_accepted_size_and_no_transparency() {
        let png = |width: u32, height: u32, kind: u8| {
            let mut head = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            head.extend(width.to_be_bytes());
            head.extend(height.to_be_bytes());
            head.extend([8, kind, 0, 0, 0]);
            head
        };
        assert_eq!(refused(&png(2560, 1600, 2)), None);
        assert!(
            refused(&png(2560, 1600, 6))
                .unwrap()
                .contains("transparency")
        );
        assert!(refused(&png(1024, 768, 2)).unwrap().contains("1024"));
        assert!(refused(&[0; 40]).is_some());
    }
}
