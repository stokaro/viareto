//! The policies that a management tool writes into the registry.
//!
//! Only an administrator can write below `Software\Policies`. A value for the
//! computer comes before the same one for the user, as Windows has it for its
//! own policies.

use serde_json::{Map, Value};
use viareto_core::managed::templates::REGISTRY;
use viareto_core::ports::PortError;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

pub fn policies() -> Result<Map<String, Value>, PortError> {
    read(&[LOCAL_MACHINE, CURRENT_USER], REGISTRY)
}

fn read(roots: &[&Key], place: &str) -> Result<Map<String, Value>, PortError> {
    let mut policies = Map::new();
    for key in roots.iter().filter_map(|root| root.open(place).ok()) {
        let values = key.values();
        let values = values.map_err(|error| PortError::new(format!("{place}: {error}")))?;
        for (name, value) in values {
            let value = json(value).map_err(|why| PortError::new(format!("{name}: {why}")))?;
            policies.entry(name).or_insert(value);
        }
    }
    Ok(policies)
}

/// A long text comes in lines, because an editor for policies shows one line
/// of a text and several of a list.
fn json(value: windows_registry::Value) -> Result<Value, String> {
    let read = match value.ty() {
        Type::String | Type::ExpandString => String::try_from(value).map(Value::from),
        Type::MultiString => Vec::<String>::try_from(value).map(|lines| lines.join("\n").into()),
        Type::U32 => u32::try_from(value).map(Value::from),
        _ => return Err("it is neither a text nor a number".to_owned()),
    };
    read.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_computer_comes_before_the_user() {
        let root = format!(r"Software\ViaretoPolicyTest-{}", std::process::id());
        let roots = ["computer", "user"]
            .map(|name| CURRENT_USER.create(format!(r"{root}\{name}")).unwrap());
        let [computer, user] = &roots;
        let look = || read(&[computer, user], "Viareto");
        assert_eq!(look(), Ok(Map::new()));

        let [of_computer, of_user] = [computer, user].map(|root| root.create("Viareto").unwrap());
        of_user.set_string("Organization", "User").unwrap();
        of_user.set_u32("AllowScripts", 0).unwrap();
        of_computer.set_string("Organization", "Computer").unwrap();
        let lines = ["{", "\"links\": {\"clean\": false}", "}"];
        of_computer.set_multi_string("Settings", &lines).unwrap();
        let policies = Value::Object(look().unwrap());
        assert_eq!(
            policies,
            json!({
                "Organization": "Computer",
                "AllowScripts": 0,
                "Settings": lines.join("\n"),
            })
        );
        let content = policies.to_string();
        let managed = viareto_core::managed::Managed::parse(content.as_bytes()).unwrap();
        assert_eq!((managed.organization(), managed.locked()), ("Computer", 2));
        of_user.set_bytes("Rules", Type::Bytes, &[1, 2]).unwrap();
        assert!(look().is_err());
        CURRENT_USER.remove_tree(&root).unwrap();
    }
}
