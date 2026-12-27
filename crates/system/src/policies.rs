//! What an organization has set on this computer.
//!
//! Each system has a place that a management tool fills and a user cannot
//! write to. `docs/managed-settings.md` names them. The answer is one JSON
//! object with the policies by their names, on every system.

#[cfg(any(target_os = "linux", test))]
use std::path::Path;

#[cfg(any(target_os = "linux", test))]
use serde_json::Map;
use serde_json::Value;
use viareto_core::ports::PortError;

/// The policies of this computer, or `None` when nobody manages it.
pub fn read() -> Result<Option<Vec<u8>>, PortError> {
    let policies = crate::platform_policies()?;
    Ok((!policies.is_empty()).then(|| Value::Object(policies).to_string().into_bytes()))
}

/// Every file in the folder, in the order of their names. A policy in a later
/// file takes the place of the same one before it, and lists of rules come
/// one after the other.
#[cfg(any(target_os = "linux", test))]
pub fn from_folder(folder: &Path) -> Result<Map<String, Value>, PortError> {
    let failed = |path: &Path, why: &dyn std::fmt::Display| {
        PortError::new(format!("{}: {why}", path.display()))
    };
    let mut policies = Map::new();
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(policies),
        Err(error) => return Err(failed(folder, &error)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| failed(folder, &error))?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    files.sort();
    for path in files {
        let content = std::fs::read(&path).map_err(|error| failed(&path, &error))?;
        let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&content);
        let fields: Map<String, Value> =
            serde_json::from_slice(content).map_err(|error| failed(&path, &error))?;
        for (name, value) in fields {
            match (policies.get_mut(&name), value) {
                (Some(Value::Array(before)), Value::Array(mut more)) => before.append(&mut more),
                (_, value) => _ = policies.insert(name, value),
            }
        }
    }
    Ok(policies)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn files_are_read_in_the_order_of_their_names() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, content: &str| {
            std::fs::write(folder.path().join(name), content).unwrap();
        };
        assert_eq!(from_folder(&folder.path().join("none")), Ok(Map::new()));
        assert_eq!(from_folder(folder.path()), Ok(Map::new()));
        write("20-more.json", r#"{"Rules": [2], "AllowScripts": false}"#);
        write("10-first.json", r#"{"Rules": [1], "AllowScripts": true}"#);
        write("notes.txt", "nothing");
        let policies = Value::Object(from_folder(folder.path()).unwrap());
        assert_eq!(policies, json!({ "Rules": [1, 2], "AllowScripts": false }));
        write("30-half.json", r#"{"Rules": ["#);
        let why = from_folder(folder.path()).unwrap_err().to_string();
        assert!(why.contains("30-half.json"), "{why}");
    }
}
