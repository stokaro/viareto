//! Strings that macOS reads without starting the application. The English
//! value is the key used by the Services menu or by the Swift compiler.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use fluent_syntax::ast::{Expression, InlineExpression, Pattern, PatternElement};
use serde_json::Value;

use super::{ENGLISH, MESSAGES, Messages};
use crate::Result;

pub(super) const FILE: &str = "apple.ftl";

/// macOS can substitute a Shortcuts parameter or a single system error.
/// No Fluent engine runs in the system menu. Do not copy a format directive
/// from the catalog into a string that Swift will use as a format.
pub(super) fn render(value: &Pattern<&str>) -> Result<String> {
    let mut output = String::new();
    let mut seen = BTreeSet::new();
    for element in &value.elements {
        match element {
            PatternElement::TextElement { value } if !value.contains(['%', '$']) => {
                output.push_str(value);
            }
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::VariableReference { id }),
            } if seen.insert(id.name) => match id.name {
                "reason" => output.push_str("%@"),
                name => write!(output, "${{{name}}}")?,
            },
            _ => return Err("use plain text with each parameter once".into()),
        }
    }
    Ok(output)
}

/// Read the actual menu declaration. The system uses the default strings for
/// lookup in ServicesMenu.strings, including the descriptions.
pub fn services(root: &Path, contents: &Path) -> Result<()> {
    let result = Command::new("/usr/bin/plutil")
        .args(["-extract", "NSServices", "json", "-o", "-"])
        .arg(contents.join("Info.plist"))
        .output()?;
    if !result.status.success() {
        return Err("cannot read the Services menu from Info.plist".into());
    }
    let entries: Vec<Value> = serde_json::from_slice(&result.stdout)?;
    let mut keys = BTreeSet::new();
    for entry in &entries {
        for value in [
            &entry["NSMenuItem"]["default"],
            &entry["NSServiceDescription"],
        ] {
            keys.insert(value.as_str().ok_or("missing Services text")?.to_owned());
        }
    }
    install(root, contents, "ServicesMenu", "mac-service-", &keys)
}

/// Include the summaries from appintentsmetadataprocessor as well as the
/// keys from each Swift source. A lone %@ is a name or diagnostic supplied
/// at runtime. Never translate it.
pub fn shortcuts(root: &Path, contents: &Path, extracted: &Path, hosted: bool) -> Result<()> {
    let mut keys = BTreeSet::new();
    for entry in fs::read_dir(extracted)? {
        let path = entry?.path();
        if path.extension().is_none_or(|ext| ext != "stringsdata") {
            continue;
        }
        let data: Value = serde_json::from_slice(&fs::read(path)?)?;
        let Some(items) = data["tables"]["Localizable"].as_array() else {
            continue;
        };
        for item in items {
            let key = item["key"].as_str().ok_or("missing Shortcuts key")?;
            if key != "%@" {
                keys.insert(key.to_owned());
            }
        }
    }
    let prefix = if hosted { HOSTED } else { INTENT };
    install(root, contents, "Localizable", prefix, &keys)
}

const INTENT: &str = "intent-";
const HOSTED: &str = "intent-sandbox-";

/// Both hosts use the same fields. A few descriptions would promise browser
/// profiles in the sandbox. The compiler checks the exact set for each host.
fn belongs(english: &Messages, name: &str, prefix: &str) -> bool {
    if name.starts_with(HOSTED) {
        return prefix == HOSTED;
    }
    if prefix == HOSTED {
        return name
            .strip_prefix(INTENT)
            .is_some_and(|suffix| !english.contains_key(&format!("{HOSTED}{suffix}")));
    }
    name.starts_with(prefix)
}

fn strings(
    english: &Messages,
    own: &Messages,
    prefix: &str,
    keys: &BTreeSet<String>,
) -> Result<String> {
    let mut pairs = BTreeMap::new();
    for (name, entry) in english {
        if let Some(key) = &entry.native
            && belongs(english, name, prefix)
        {
            if let Some(other) = own.get(name)
                && (other.values != entry.values || other.native.is_none())
            {
                return Err(
                    format!("{}: {name} has different parameters or table", other.file).into(),
                );
            }
            let translated = own.get(name).and_then(|message| message.native.as_ref());
            if pairs.insert(key, translated.unwrap_or(key)).is_some() {
                return Err(format!("duplicate native key {key:?}").into());
            }
        }
    }
    let have = pairs.keys().copied().cloned().collect::<BTreeSet<_>>();
    if &have != keys {
        let missing: Vec<_> = keys.difference(&have).collect();
        let unused: Vec<_> = have.difference(keys).collect();
        return Err(format!(
            "{FILE} for {prefix} has missing {missing:?} and unused {unused:?} keys"
        )
        .into());
    }

    let mut table = String::new();
    for (key, value) in pairs {
        // The property list reader accepts quoted strings with backslash escapes.
        writeln!(
            table,
            "{} = {};",
            serde_json::to_string(key)?,
            serde_json::to_string(value)?
        )?;
    }
    Ok(table)
}

fn install(
    root: &Path,
    contents: &Path,
    table: &str,
    prefix: &str,
    keys: &BTreeSet<String>,
) -> Result<()> {
    let mut problems = Vec::new();
    let folder = root.join(MESSAGES);
    let english = super::read(&folder.join(ENGLISH), ENGLISH, &mut problems)?;
    for language in super::languages(&folder)? {
        let own = super::read(&folder.join(&language), &language, &mut problems)?;
        let result = strings(&english, &own, prefix, keys)?;
        let dir = contents.join("Resources").join(format!("{language}.lproj"));
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{table}.strings")), result)?;
    }
    if !problems.is_empty() {
        return Err(problems.join("\n").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(contents: &str) -> (Messages, Vec<String>) {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(FILE), contents).unwrap();
        let mut problems = Vec::new();
        let messages = super::super::read(temp.path(), "test", &mut problems).unwrap();
        (messages, problems)
    }

    fn good(contents: &str) -> Messages {
        let (messages, problems) = catalog(contents);
        assert!(problems.is_empty(), "{problems:?}");
        messages
    }

    #[test]
    fn an_action_can_move_its_parameters_and_fall_back_to_english() {
        let english = good(
            "intent-open = Open { $links } in { $browser }\nintent-failure = Problem: { $reason }",
        );
        let other = good("intent-open = In { $browser }, open { $links }");
        let keys = BTreeSet::from(["Open ${links} in ${browser}".into(), "Problem: %@".into()]);
        let table = strings(&english, &other, "intent-", &keys).unwrap();
        assert_eq!(
            table,
            concat!(
                "\"Open ${links} in ${browser}\" = \"In ${browser}, open ${links}\";\n",
                "\"Problem: %@\" = \"Problem: %@\";\n"
            )
        );
        let missing = good("intent-open = Open { $links }");
        assert!(strings(&english, &missing, "intent-", &keys).is_err());
    }

    #[test]
    fn the_sandbox_replaces_only_the_labels_that_mention_profiles() {
        let catalog = good(
            "intent-open = Open\nintent-start = Browser or profile\nintent-sandbox-start = Browser\nmac-service-open = Open links",
        );
        let other = good("intent-open = Ouvrir\nintent-start = Navigateur ou profil");
        let hosted = BTreeSet::from(["Open".to_owned(), "Browser".to_owned()]);
        let ordinary = BTreeSet::from(["Open".to_owned(), "Browser or profile".to_owned()]);
        let inside = strings(&catalog, &other, HOSTED, &hosted).unwrap();
        assert!(inside.contains("\"Browser\" = \"Browser\";"));
        assert!(inside.contains("\"Open\" = \"Ouvrir\";"));
        let outside = strings(&catalog, &other, INTENT, &ordinary).unwrap();
        assert!(outside.contains("Navigateur ou profil"));
        assert!(strings(&catalog, &other, HOSTED, &ordinary).is_err());
        assert!(strings(&catalog, &other, INTENT, &hosted).is_err());
    }

    #[test]
    fn the_menu_uses_its_own_table_and_a_quoted_key() {
        let english = good("mac-service-one = Open \"one\"\nintent-first = An action");
        let other = good("mac-service-one = Choose \\\"one\\\"");
        let keys = BTreeSet::from(["Open \"one\"".into()]);
        let table = strings(&english, &other, "mac-service-", &keys).unwrap();
        assert_eq!(
            table.trim_end(),
            r#""Open \"one\"" = "Choose \\\"one\\\"";"#
        );
        let wrong = BTreeSet::from(["Another name".into()]);
        let error = strings(&english, &other, "mac-service-", &wrong).unwrap_err();
        assert!(error.to_string().contains("Another name"));
        assert!(error.to_string().contains("Open"));
    }

    #[test]
    fn refuse_unused_and_ambiguous_keys_and_unexpected_formatting() {
        let duplicate = good("intent-first = Name\nintent-next = Name");
        let keys = BTreeSet::from(["Name".into()]);
        assert!(strings(&duplicate, &duplicate, "intent-", &keys).is_err());
        for text in [
            "intent-example = %d",
            "intent-example = ${ $links }",
            "intent-example = { $links } twice { $links }",
            "intent-example = { another-message }",
            "unknown-table = Name",
        ] {
            assert!(!catalog(text).1.is_empty(), "{text}");
        }
    }
}
