//! What an automation of the user gets to know about a link.
//!
//! Viareto writes it to a file and passes the path of the file. Nothing of a
//! link is on a command line, so nothing of it can be read as a command.
//! `docs/automation.md` describes the file.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::link::Link;
use crate::request::{Channel, Key, SourceApp};
use crate::say;
use crate::target::AutomationTarget;

/// Raise it when a field changes its meaning or goes away.
pub const SCHEMA_VERSION: u64 = 1;

/// Stands for the path of the file in an argument.
pub const PLACEHOLDER: &str = "{context}";

/// How long an automation may take. Afterwards the link opens in the browser.
pub const DEADLINE: Duration = Duration::from_secs(60);

/// The rule that runs the automation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuleName {
    pub id: String,
    pub name: String,
}

/// A link and what is known about its click.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Context {
    /// The link as it would open, after everything that changes links.
    pub link: Link,
    /// The link as it arrived.
    pub arrived: Link,
    pub channel: Channel,
    /// `None` when nobody knows the app.
    pub source: Option<SourceApp>,
    /// `None` when the system does not tell which keys are held.
    pub keys: Option<Vec<Key>>,
    pub rule: Option<RuleName>,
    /// The rule or the sender asks to stay in the background.
    pub background: bool,
}

/// The content of the file.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ContextFile {
    pub schema_version: u64,
    /// When the automation started, in milliseconds since 1970.
    pub opened: u64,
    #[serde(flatten)]
    pub context: Context,
}

impl ContextFile {
    pub fn new(context: Context, now: SystemTime) -> ContextFile {
        let opened = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        ContextFile {
            schema_version: SCHEMA_VERSION,
            opened: u64::try_from(opened.as_millis()).unwrap_or(u64::MAX),
            context,
        }
    }

    pub fn content(&self) -> Vec<u8> {
        let mut content = serde_json::to_vec_pretty(self).unwrap_or_default();
        content.push(b'\n');
        content
    }

    /// Reads a file, or says what is wrong with it.
    pub fn read(content: &[u8]) -> Result<ContextFile, String> {
        let value: Value = serde_json::from_slice(content)
            .map_err(|error| say!("context-invalid", error = error.to_string()))?;
        match value.get("schema_version").and_then(Value::as_u64) {
            None => Err(say!("context-no-version")),
            Some(SCHEMA_VERSION) => serde_json::from_value(value)
                .map_err(|error| say!("context-not-ours", error = error.to_string())),
            Some(version) => Err(say!(
                "context-version",
                version = version.to_string(),
                schema_version = SCHEMA_VERSION
            )),
        }
    }
}

impl AutomationTarget {
    /// The arguments with the path of the context file in them.
    pub fn arguments_for(&self, file: &str) -> Vec<String> {
        let arguments = self.arguments.iter();
        arguments
            .map(|argument| argument.replace(PLACEHOLDER, file))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::request::Confidence;
    use crate::target::Extra;

    fn context() -> Context {
        Context {
            link: Link::parse("https://example.com/a?b=c").unwrap(),
            arrived: Link::parse("https://example.com/a?b=c&utm_source=x").unwrap(),
            channel: Channel::Click,
            source: Some(SourceApp {
                id: "com.example.chat".into(),
                name: "Chat".to_owned(),
                confidence: Confidence::Certain,
            }),
            keys: Some(vec![Key::Shift]),
            rule: Some(RuleName {
                id: "rule-1".to_owned(),
                name: "Read later".to_owned(),
            }),
            background: false,
        }
    }

    #[test]
    fn the_file_is_the_documented_one() {
        let now = UNIX_EPOCH + Duration::from_millis(1_798_020_000_000);
        let file = ContextFile::new(context(), now);
        let written: Value = serde_json::from_slice(&file.content()).unwrap();
        assert_eq!(
            written,
            json!({
                "schema_version": 1,
                "opened": 1_798_020_000_000_u64,
                "link": "https://example.com/a?b=c",
                "arrived": "https://example.com/a?b=c&utm_source=x",
                "channel": "click",
                "source": { "id": "com.example.chat", "name": "Chat", "confidence": "certain" },
                "keys": ["shift"],
                "rule": { "id": "rule-1", "name": "Read later" },
                "background": false
            })
        );
        assert_eq!(ContextFile::read(&file.content()), Ok(file));
    }

    #[test]
    fn what_is_not_known_is_null() {
        let unknown = Context {
            source: None,
            keys: None,
            rule: None,
            ..context()
        };
        let file = ContextFile::new(unknown, UNIX_EPOCH);
        let written: Value = serde_json::from_slice(&file.content()).unwrap();
        for field in ["source", "keys", "rule"] {
            assert_eq!(written.get(field), Some(&Value::Null), "{field}");
        }
        assert_eq!(ContextFile::read(&file.content()), Ok(file));
    }

    #[test]
    fn another_file_is_refused_with_a_reason() {
        for (content, why) in [
            ("", "not JSON"),
            ("[]", "no schema_version"),
            (r#"{"schema_version":2}"#, "version 2"),
            (r#"{"schema_version":1}"#, "missing field"),
        ] {
            let error = ContextFile::read(content.as_bytes()).unwrap_err();
            assert!(error.contains(why), "{content}: {error}");
        }
        // A later version of the program can add a field.
        let mut value = serde_json::to_value(ContextFile::new(context(), UNIX_EPOCH)).unwrap();
        value["new"] = json!(true);
        assert!(ContextFile::read(value.to_string().as_bytes()).is_ok());
    }

    #[test]
    fn the_path_replaces_its_placeholder_everywhere() {
        let automation = AutomationTarget {
            run: "save".to_owned(),
            arguments: ["-v", "{context}", "--file={context}", "{other}"]
                .map(str::to_owned)
                .to_vec(),
            confirmed: true,
            extra: Extra::new(),
        };
        assert_eq!(
            automation.arguments_for("/run/a b.json"),
            ["-v", "/run/a b.json", "--file=/run/a b.json", "{other}"]
        );
    }
}
