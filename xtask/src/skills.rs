//! Checks the skills for coding agents in `.agents/skills`, and writes the
//! entry points that Claude Code looks for.
//!
//! The front matter has exactly two lines, a name and a description in
//! quotes, so no reader for YAML is needed. After the validator of ArcForge.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::Result;

const SKILLS: &str = ".agents/skills";
const ENTRIES: &str = ".claude/skills";
const FILE: &str = "SKILL.md";
const MARKER: &str =
    "<!-- Written by cargo xtask skills-sync. Edit the file in .agents/skills. -->";
/// A longer text is a document, and belongs into `docs`.
const MOST_WORDS: usize = 900;

pub fn skills(root: &Path, write: bool) -> Result<()> {
    let names = names(&root.join(SKILLS))?;
    if names.is_empty() {
        return Err(format!("{SKILLS} has no skill").into());
    }
    let guide = fs::read_to_string(root.join("AGENTS.md"))?;
    let mut old = Vec::new();
    for name in &names {
        let source = format!("{SKILLS}/{name}/{FILE}");
        let path = root.join(&source);
        let text = fs::read_to_string(&path).map_err(|error| format!("{source}: {error}"))?;
        let text = text.replace("\r\n", "\n");
        let (description, body) = parse(name, &text).map_err(|why| format!("{source}: {why}"))?;
        check_links(root, &path, body).map_err(|why| format!("{source}: {why}"))?;
        if !guide.contains(&format!("]({source})")) {
            return Err(format!("AGENTS.md does not list {source}").into());
        }
        let entry = root.join(ENTRIES).join(name).join(FILE);
        let wanted = entry_point(name, &description)?;
        let there = fs::read_to_string(&entry).map(|text| text.replace("\r\n", "\n"));
        if there.is_ok_and(|there| there == wanted) {
            continue;
        }
        if write {
            fs::create_dir_all(entry.parent().ok_or("an entry point has no folder")?)?;
            fs::write(&entry, wanted)?;
            println!("wrote {}", entry.display());
        } else {
            old.push(format!("{ENTRIES}/{name}/{FILE}"));
        }
    }
    // One whose skill is gone would lead nowhere.
    let left = self::names(&root.join(ENTRIES))?;
    if let Some(name) = left.difference(&names).next() {
        return Err(format!("{ENTRIES}/{name} has no skill in {SKILLS}; remove it").into());
    }
    match old.as_slice() {
        [] => Ok(()),
        old => Err(format!(
            "{} is missing or old; run cargo xtask skills-sync",
            old.join(", ")
        )
        .into()),
    }
}

fn names(folder: &Path) -> Result<BTreeSet<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(format!("{}: {error}", folder.display()).into()),
    };
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(names)
}

/// The description, and the text after the front matter.
fn parse<'a>(name: &str, text: &'a str) -> std::result::Result<(String, &'a str), String> {
    let rest = text
        .strip_prefix("---\n")
        .ok_or("it does not begin with front matter")?;
    let (front, body) = rest
        .split_once("\n---\n")
        .ok_or("the front matter has no end")?;
    let lines: Vec<&str> = front.lines().collect();
    let [first, second] = lines.as_slice() else {
        return Err("the front matter has other lines than name and description".to_owned());
    };
    if first.strip_prefix("name: ") != Some(name) {
        return Err("the name is not that of the folder".to_owned());
    }
    if !name.starts_with("viareto-") {
        return Err("the name does not begin with viareto-".to_owned());
    }
    let description = second
        .strip_prefix("description: ")
        .ok_or("the second line is no description")?;
    let description: String = serde_json::from_str(description)
        .map_err(|_| "the description is not in quotes on one line".to_owned())?;
    // It is all that an agent sees before it decides.
    let length = description.chars().count();
    if !(40..=1024).contains(&length) {
        return Err(format!(
            "the description has {length} characters, not 40 to 1024"
        ));
    }
    match body.split_whitespace().count() {
        0 => Err("it has no text".to_owned()),
        words if words > MOST_WORDS => Err(format!("it has {words} words, more than {MOST_WORDS}")),
        _ => Ok((description, body)),
    }
}

fn entry_point(name: &str, description: &str) -> Result<String> {
    Ok(format!(
        "---\nname: {name}\ndescription: {}\n---\n\n{MARKER}\n\nRead [AGENTS.md](../../../AGENTS.md), \
         and then [the skill itself](../../../{SKILLS}/{name}/{FILE}) as a whole.\n",
        serde_json::to_string(description)?
    ))
}

/// Links to files of the repository have to lead somewhere. A link to a
/// heading is compared with the headings of the file.
fn check_links(root: &Path, source: &Path, body: &str) -> std::result::Result<(), String> {
    let folder = source.parent().ok_or("it has no folder")?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    for part in body.split("](").skip(1) {
        let Some((target, _)) = part.split_once(')') else {
            continue;
        };
        if target.contains("://") {
            continue;
        }
        let (file, heading) = target.split_once('#').unwrap_or((target, ""));
        let path: PathBuf = if file.is_empty() {
            source.to_owned()
        } else {
            folder.join(file)
        };
        let found = path.canonicalize();
        let found = found.map_err(|_| format!("the link {target} leads nowhere"))?;
        if !found.starts_with(&root) {
            return Err(format!("the link {target} leads out of the repository"));
        }
        if !heading.is_empty() {
            let text = fs::read_to_string(&found).map_err(|error| error.to_string())?;
            if !text
                .lines()
                .any(|line| anchor(line).as_deref() == Some(heading))
            {
                return Err(format!("the link {target} has no such heading"));
            }
        }
    }
    Ok(())
}

/// The name that GitHub gives a heading.
fn anchor(line: &str) -> Option<String> {
    let title = line.trim_start_matches('#');
    if title.len() == line.len() || !title.starts_with(' ') {
        return None;
    }
    let letters = title.trim().chars().filter_map(|letter| match letter {
        ' ' => Some('-'),
        '-' | '_' => Some(letter),
        letter if letter.is_alphanumeric() => Some(letter),
        _ => None,
    });
    Some(letters.collect::<String>().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "---\nname: viareto-a\ndescription: \"Do something about the picker when it \
                        looks wrong on one system.\"\n---\n\n# A\n\nSee [the guide](../../../AGENTS.md#one-two).\n";

    /// A repository with one skill.
    fn repository(skill: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(".agents/skills/viareto-a/SKILL.md", skill);
        write(
            "AGENTS.md",
            "# Guide\n\n## One, two!\n\n[A](.agents/skills/viareto-a/SKILL.md)\n",
        );
        root
    }

    #[test]
    fn an_entry_point_is_written_and_kept_in_step() {
        let root = repository(GOOD);
        let old = skills(root.path(), false).unwrap_err().to_string();
        assert!(old.contains("skills-sync"), "{old}");
        skills(root.path(), true).unwrap();
        skills(root.path(), false).unwrap();
        let entry = root.path().join(".claude/skills/viareto-a/SKILL.md");
        let text = fs::read_to_string(&entry).unwrap();
        assert!(text.contains("about the picker") && text.contains(MARKER));
        fs::write(&entry, "mine").unwrap();
        assert!(skills(root.path(), false).is_err());
        fs::create_dir_all(root.path().join(".claude/skills/viareto-gone")).unwrap();
        let left = skills(root.path(), true).unwrap_err().to_string();
        assert!(left.contains("viareto-gone"), "{left}");
    }

    #[test]
    fn a_bad_skill_is_refused() {
        for (from, to, why) in [
            ("---\nname", "name", "front matter"),
            ("name: viareto-a", "name: viareto-b", "name"),
            ("description: \"Do", "description: Do", "quotes"),
            (
                "name: viareto-a\n",
                "name: viareto-a\nmodel: x\n",
                "other lines",
            ),
            ("../../../AGENTS.md", "../../../GONE.md", "leads nowhere"),
            ("#one-two", "#three", "no such heading"),
            (
                "../../../AGENTS.md#one-two",
                "../../../../..",
                "out of the repository",
            ),
            (
                "# A\n\nSee [the guide](../../../AGENTS.md#one-two).\n",
                "",
                "no text",
            ),
        ] {
            assert!(GOOD.contains(from), "{from}");
            let root = repository(&GOOD.replacen(from, to, 1));
            let error = skills(root.path(), true).unwrap_err().to_string();
            assert!(error.contains(why), "{error}: {why}");
            assert!(!root.path().join(".claude").exists());
        }
        let root = repository(GOOD);
        fs::write(root.path().join("AGENTS.md"), "# Guide\n\n## One, two!\n").unwrap();
        let error = skills(root.path(), true).unwrap_err().to_string();
        assert!(error.contains("does not list"), "{error}");
    }
}
