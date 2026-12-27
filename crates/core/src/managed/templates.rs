//! The files that management tools want: templates for the policies, and an
//! example for each system. All of them come from [`POLICIES`].

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::{Kind, POLICIES, Policy};
use crate::browsers::OWN_IDS;
use crate::feature::Platform;

/// A file for administrators.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Template {
    /// What the editor for group policies reads.
    Admx,
    /// Its words in English.
    Adml,
    /// A configuration profile for macOS.
    Profile,
    /// A file for Linux.
    Json,
}

impl Template {
    pub const ALL: [Template; 4] = [
        Template::Admx,
        Template::Adml,
        Template::Profile,
        Template::Json,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Template::Admx => "admx",
            Template::Adml => "adml",
            Template::Profile => "mobileconfig",
            Template::Json => "json",
        }
    }

    pub fn from_key(key: &str) -> Option<Template> {
        Template::ALL.into_iter().find(|one| one.key() == key)
    }

    pub fn content(self) -> String {
        match self {
            Template::Admx => admx(),
            Template::Adml => adml(),
            Template::Profile => profile(),
            Template::Json => pretty(&example(Platform::Linux)),
        }
    }
}

/// The place in the registry, below the one for the computer or the user.
pub const REGISTRY: &str = r"Software\Policies\Stokaro\Viareto";

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;")
}

fn pretty(value: &Value) -> String {
    let text = serde_json::to_string_pretty(value).expect("texts and lists serialize");
    format!("{text}\n")
}

fn admx() -> String {
    let mut policies = String::new();
    for policy in &POLICIES {
        let name = policy.name;
        let (attributes, value) = match policy.kind {
            Kind::Text => (
                format!(r#" presentation="$(presentation.{name})""#),
                format!(
                    "      <elements>\n        <text id=\"{name}\" valueName=\"{name}\" \
                     required=\"true\" />\n      </elements>\n"
                ),
            ),
            // One line of a list can have 1023 characters unless it is said
            // otherwise.
            Kind::Json => (
                format!(r#" presentation="$(presentation.{name})""#),
                format!(
                    "      <elements>\n        <multiText id=\"{name}\" valueName=\"{name}\" \
                     required=\"true\" maxLength=\"16383\" />\n      </elements>\n"
                ),
            ),
            Kind::Allowed(_) => (
                format!(r#" valueName="{name}""#),
                "      <enabledValue>\n        <decimal value=\"1\" />\n      </enabledValue>\n      \
                 <disabledValue>\n        <decimal value=\"0\" />\n      </disabledValue>\n"
                    .to_owned(),
            ),
        };
        let _ = write!(
            policies,
            "    <policy name=\"{name}\" class=\"Both\" displayName=\"$(string.{name})\" \
             explainText=\"$(string.{name}_Help)\"{attributes} key=\"{REGISTRY}\">\n      \
             <parentCategory ref=\"Viareto\" />\n      <supportedOn ref=\"Windows10\" />\n{value}    \
             </policy>\n"
        );
    }
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<policyDefinitions xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" revision="1.0" schemaVersion="1.0" xmlns="http://schemas.microsoft.com/GroupPolicy/2006/07/PolicyDefinitions">
  <policyNamespaces>
    <target prefix="viareto" namespace="Stokaro.Policies.Viareto" />
  </policyNamespaces>
  <resources minRequiredRevision="1.0" />
  <supportedOn>
    <definitions>
      <definition name="Windows10" displayName="$(string.Windows10)" />
    </definitions>
  </supportedOn>
  <categories>
    <category name="Viareto" displayName="$(string.Viareto)" />
  </categories>
  <policies>
{policies}  </policies>
</policyDefinitions>
"#
    )
}

/// The help in the editor for group policies, with what to type.
fn help(policy: &Policy) -> String {
    let example = example(Platform::Windows);
    let value = &example[policy.name];
    match policy.kind {
        Kind::Json if !value.is_null() => {
            format!(
                "{}\n\nExample:\n\n{}",
                policy.help,
                pretty(value).trim_end()
            )
        }
        _ => policy.help.to_owned(),
    }
}

fn adml() -> String {
    let mut strings = String::new();
    let mut presentations = String::new();
    for policy in &POLICIES {
        let (name, title) = (policy.name, escaped(policy.title));
        let help = escaped(&help(policy));
        let _ = write!(
            strings,
            "      <string id=\"{name}\">{title}</string>\n      \
             <string id=\"{name}_Help\">{help}</string>\n"
        );
        match policy.kind {
            Kind::Text => {
                let _ = write!(
                    presentations,
                    "      <presentation id=\"{name}\">\n        <textBox refId=\"{name}\">\n          \
                     <label>{title}:</label>\n        </textBox>\n      </presentation>\n"
                );
            }
            Kind::Json => {
                let _ = write!(
                    presentations,
                    "      <presentation id=\"{name}\">\n        <multiTextBox refId=\"{name}\" \
                     defaultHeight=\"10\">{title} (JSON):</multiTextBox>\n      </presentation>\n"
                );
            }
            Kind::Allowed(_) => {}
        }
    }
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<policyDefinitionResources xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" revision="1.0" schemaVersion="1.0" xmlns="http://schemas.microsoft.com/GroupPolicy/2006/07/PolicyDefinitions">
  <displayName>Viareto</displayName>
  <description>Rules and settings of Viareto that an organization manages</description>
  <resources>
    <stringTable>
      <string id="Viareto">Viareto</string>
      <string id="Windows10">Windows 10, version 1809, and later</string>
{strings}    </stringTable>
    <presentationTable>
{presentations}    </presentationTable>
  </resources>
</policyDefinitionResources>
"#
    )
}

/// Something of each kind, with names that nobody has.
pub fn example(platform: Platform) -> Value {
    let browser = match platform {
        Platform::Macos => "com.google.Chrome",
        Platform::Windows => "Google Chrome",
        Platform::Linux => "google-chrome",
    };
    json!({
        "Organization": "Example Corp",
        "Rules": [{
            "name": "Intranet",
            "matchers": [{ "type": "domain", "values": ["corp.example", "wiki.example"] }],
            "target": { "type": "browser", "browser": browser, "profile": "Default" },
        }],
        "Settings": { "links": { "open_protected": true } },
        "Recommended": { "picker": { "last_choice": true } },
        "AllowScripts": false,
    })
}

/// A value as a property list, `depth` steps into it.
fn plist(value: &Value, depth: usize) -> String {
    let space = "\t".repeat(depth);
    match value {
        Value::Bool(yes) => format!("{space}<{yes}/>\n"),
        Value::Number(number) => format!("{space}<integer>{number}</integer>\n"),
        Value::String(text) => format!("{space}<string>{}</string>\n", escaped(text)),
        Value::Null => String::new(),
        Value::Array(values) => {
            let values: String = values.iter().map(|value| plist(value, depth + 1)).collect();
            format!("{space}<array>\n{values}{space}</array>\n")
        }
        Value::Object(fields) => {
            let fields = fields.iter().map(|(name, value)| {
                format!(
                    "{space}\t<key>{}</key>\n{}",
                    escaped(name),
                    plist(value, depth + 1)
                )
            });
            let fields: String = fields.collect();
            format!("{space}<dict>\n{fields}{space}</dict>\n")
        }
    }
}

fn profile() -> String {
    let own = OWN_IDS[0];
    let mut settings = example(Platform::Macos);
    settings["PayloadType"] = own.into();
    settings["PayloadIdentifier"] = "com.example.viareto.settings".into();
    settings["PayloadUUID"] = "6B1E8E0B-2D0A-4C55-9C1B-0D5E3B7C1A02".into();
    settings["PayloadVersion"] = 1.into();
    settings["PayloadDisplayName"] = "Viareto".into();
    let whole = json!({
        "PayloadType": "Configuration",
        "PayloadIdentifier": "com.example.viareto",
        "PayloadUUID": "0B7F0B3C-6C55-4E3B-8F39-5A0C6E7B9D01",
        "PayloadVersion": 1,
        "PayloadDisplayName": "Viareto",
        "PayloadOrganization": "Example Corp",
        "PayloadScope": "System",
        "PayloadContent": [settings],
    });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST \
         1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist \
         version=\"1.0\">\n{}</plist>\n",
        plist(&whole, 0)
    )
}

/// The table in the documentation.
pub fn table() -> String {
    let mut table = "| Policy | Value | What it does |\n| --- | --- | --- |\n".to_owned();
    for policy in &POLICIES {
        let kind = match policy.kind {
            Kind::Text => "Text",
            Kind::Json => "List or object",
            Kind::Allowed(_) => "Yes or no. Yes when it is not set",
        };
        let help = policy.help.replace('|', "\\|");
        let _ = writeln!(table, "| `{}` | {kind} | {help} |", policy.name);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::managed::Managed;

    #[test]
    fn the_examples_can_be_used() {
        for platform in Platform::ALL {
            let example = example(platform).to_string();
            let managed = Managed::parse(example.as_bytes()).unwrap();
            assert_eq!(managed.unknown, Vec::<String>::new());
            assert_eq!((managed.rules().len(), managed.locked()), (1, 2));
        }
    }

    #[test]
    fn every_policy_is_in_every_template() {
        let (admx, adml) = (admx(), adml());
        for policy in &POLICIES {
            let name = policy.name;
            assert!(admx.contains(&format!("valueName=\"{name}\"")), "{name}");
            for id in [name.to_owned(), format!("{name}_Help")] {
                assert!(admx.contains(&format!("$(string.{id})")), "{id}");
                assert!(adml.contains(&format!("<string id=\"{id}\">")), "{id}");
            }
            let is_presented = admx.contains(&format!("$(presentation.{name})"));
            assert_eq!(
                is_presented,
                adml.contains(&format!("<presentation id=\"{name}\">"))
            );
            assert!(table().contains(&format!("| `{name}` |")));
        }
        for key in Template::ALL {
            assert_eq!(Template::from_key(key.key()), Some(key));
            assert!(key.content().ends_with('\n'));
        }
    }
}
