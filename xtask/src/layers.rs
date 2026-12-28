//! The dependency and license boundaries of the workspace.
//!
//! Every workspace crate is registered in [`CRATES`] with its license, the
//! workspace crates it may depend on, and whether it has to stay headless. A
//! new crate that is not registered fails the check: decide its layer first.
//! Correct a dependency that points the wrong way; do not relax its rule.
//!
//! `docs/architecture.md` and `docs/decisions/licensing.md` have the reasons.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::Result;

const MIT: &str = "MIT";
const POLYFORM: &str = "LicenseRef-PolyForm-Strict-1.0.0";

struct Layer {
    name: &'static str,
    license: &'static str,
    /// The workspace crates it may name as a dependency of any kind.
    may_use: &'static [&'static str],
    /// A headless crate has no toolkit or windowing library anywhere in its
    /// dependency graph, development and build dependencies included.
    headless: bool,
}

const CRATES: &[Layer] = &[
    Layer {
        name: "viareto-core",
        license: MIT,
        may_use: &[],
        headless: true,
    },
    Layer {
        name: "viareto-ui-model",
        license: MIT,
        may_use: &[],
        headless: true,
    },
    Layer {
        name: "viareto-system",
        license: MIT,
        may_use: &["viareto-core"],
        headless: true,
    },
    Layer {
        name: "viareto-script",
        license: MIT,
        may_use: &["viareto-core"],
        headless: true,
    },
    Layer {
        name: "viareto-launcher",
        license: MIT,
        may_use: &["viareto-core", "viareto-system"],
        headless: true,
    },
    Layer {
        name: "viareto-cli",
        license: MIT,
        may_use: &["viareto-core", "viareto-script", "viareto-system"],
        headless: true,
    },
    Layer {
        name: "viareto-platform-macos",
        license: POLYFORM,
        may_use: &["viareto-ui-model"],
        headless: false,
    },
    Layer {
        name: "viareto-platform-windows",
        license: POLYFORM,
        may_use: &["viareto-ui-model"],
        headless: false,
    },
    Layer {
        name: "viareto-platform-linux",
        license: MIT,
        may_use: &["viareto-ui-model"],
        headless: false,
    },
    Layer {
        name: "viareto-platform-kde",
        license: MIT,
        may_use: &["viareto-ui-model"],
        headless: false,
    },
    Layer {
        name: "viareto",
        license: MIT,
        may_use: &[
            "viareto-core",
            "viareto-script",
            "viareto-system",
            "viareto-ui-model",
            "viareto-platform-macos",
            "viareto-platform-windows",
            "viareto-platform-linux",
            "viareto-platform-kde",
        ],
        headless: false,
    },
    Layer {
        name: "xtask",
        license: MIT,
        may_use: &[],
        headless: true,
    },
];

/// Toolkit, windowing and tray libraries. None may appear below a headless
/// crate. Add a library here when a shell starts to use it.
const TOOLKITS: &[&str] = &[
    "cxx-qt",
    "cxx-qt-build",
    "cxx-qt-lib",
    "eframe",
    "egui",
    "gdk4",
    "global-hotkey",
    "gtk4",
    "iced",
    "ksni",
    "libadwaita",
    "muda",
    "objc2-app-kit",
    "rfd",
    "slint",
    "tao",
    "tray-icon",
    "winit",
    "wry",
];

pub fn check(root: &Path) -> Result<()> {
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--all-features",
        ])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let problems = problems(&metadata, |manifest_dir| {
        std::fs::read_to_string(manifest_dir.join("LICENSE")).ok()
    })?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "workspace boundaries are broken:\n  {}",
            problems.join("\n  ")
        )
        .into())
    }
}

/// Every broken rule in `cargo metadata` output. `crate_license` reads the
/// `LICENSE` file beside a manifest, or `None` when the crate has none.
fn problems(
    metadata: &Value,
    crate_license: impl Fn(&Path) -> Option<String>,
) -> Result<Vec<String>> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or("metadata has no packages")?;
    let members: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("metadata has no workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut names = BTreeMap::new();
    for package in packages {
        let id = package["id"].as_str().ok_or("a package has no id")?;
        let name = package["name"].as_str().ok_or("a package has no name")?;
        names.insert(id, name);
    }
    let mut graph: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("metadata has no resolve graph")?
    {
        let id = node["id"].as_str().ok_or("a node has no id")?;
        let dependencies = node["dependencies"]
            .as_array()
            .ok_or("a node has no dependencies")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        graph.insert(id, dependencies);
    }

    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for package in packages {
        let id = package["id"].as_str().ok_or("a package has no id")?;
        if !members.contains(id) {
            continue;
        }
        let name = names[id];
        seen.insert(name);
        let Some(layer) = CRATES.iter().find(|layer| layer.name == name) else {
            problems.push(format!("{name} is not registered in xtask/src/layers.rs"));
            continue;
        };

        let license = package["license"].as_str().unwrap_or("");
        if license != layer.license {
            problems.push(format!(
                "{name} declares license {license:?}, not {:?}",
                layer.license
            ));
        }
        let manifest = package["manifest_path"]
            .as_str()
            .ok_or("a package has no manifest path")?;
        let manifest_dir = Path::new(manifest)
            .parent()
            .ok_or("a manifest has no folder")?;
        let own_license = crate_license(manifest_dir);
        match (layer.license, own_license) {
            (POLYFORM, Some(text)) => {
                if !text.starts_with("Required Notice: Copyright")
                    || !text.contains("# PolyForm Strict License 1.0.0")
                {
                    problems.push(format!(
                        "{name}'s LICENSE is not the PolyForm Strict text with its notice"
                    ));
                }
            }
            (POLYFORM, None) => problems.push(format!("{name} has no LICENSE file in its folder")),
            (_, Some(_)) => problems.push(format!(
                "{name} is under the root LICENSE and must not carry one of its own"
            )),
            (_, None) => {}
        }

        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let dependency = dependency["name"].as_str().unwrap_or("");
            let in_workspace = CRATES.iter().any(|layer| layer.name == dependency);
            if in_workspace && !layer.may_use.contains(&dependency) {
                problems.push(format!("{name} must not depend on {dependency}"));
            }
        }

        if layer.headless {
            let mut reached = BTreeSet::new();
            let mut pending = vec![id];
            while let Some(current) = pending.pop() {
                if !reached.insert(current) {
                    continue;
                }
                pending.extend(graph.get(current).into_iter().flatten().copied());
            }
            for toolkit in reached
                .iter()
                .filter_map(|id| names.get(id))
                .filter(|dependency| TOOLKITS.contains(dependency))
            {
                problems.push(format!("{name} is headless and must not reach {toolkit}"));
            }
        }
    }
    for layer in CRATES {
        if !seen.contains(layer.name) {
            problems.push(format!(
                "{} is registered in xtask/src/layers.rs and missing from the workspace",
                layer.name
            ));
        }
    }
    problems.sort();
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const POLYFORM_TEXT: &str = "Required Notice: Copyright 2026 Stokaro (https://github.com/stokaro)\n\n# PolyForm Strict License 1.0.0\n";

    fn package(name: &str, license: &str, dependencies: &[&str]) -> Value {
        json!({
            "id": name,
            "name": name,
            "license": license,
            "manifest_path": format!("/w/{name}/Cargo.toml"),
            "dependencies": dependencies.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>(),
        })
    }

    /// A workspace that follows every rule, as `(name, license, dependencies)`.
    fn valid() -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
        CRATES
            .iter()
            .map(|layer| (layer.name, layer.license, layer.may_use.to_vec()))
            .collect()
    }

    fn metadata(crates: &[(&str, &str, Vec<&str>)], external: &[&str]) -> Value {
        let mut packages: Vec<Value> = crates
            .iter()
            .map(|(name, license, dependencies)| package(name, license, dependencies))
            .collect();
        packages.extend(external.iter().map(|name| package(name, "MIT", &[])));
        let members: Vec<&str> = crates.iter().map(|(name, _, _)| *name).collect();
        let mut nodes: Vec<Value> = crates
            .iter()
            .map(|(name, _, dependencies)| json!({ "id": name, "dependencies": dependencies }))
            .collect();
        nodes.extend(
            external
                .iter()
                .map(|name| json!({ "id": name, "dependencies": [] })),
        );
        json!({ "packages": packages, "workspace_members": members, "resolve": { "nodes": nodes } })
    }

    fn licenses(manifest_dir: &Path) -> Option<String> {
        let name = manifest_dir.file_name()?.to_str()?;
        let layer = CRATES.iter().find(|layer| layer.name == name)?;
        (layer.license == POLYFORM).then(|| POLYFORM_TEXT.to_owned())
    }

    #[test]
    fn the_registered_layout_is_valid() {
        assert_eq!(
            problems(&metadata(&valid(), &[]), licenses).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_unregistered_crate_fails() {
        let mut crates = valid();
        crates.push(("viareto-extra", MIT, vec![]));
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            ["viareto-extra is not registered in xtask/src/layers.rs"]
        );
    }

    #[test]
    fn a_missing_registered_crate_fails() {
        let crates: Vec<_> = valid()
            .into_iter()
            .filter(|(name, _, _)| *name != "xtask")
            .collect();
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            ["xtask is registered in xtask/src/layers.rs and missing from the workspace"]
        );
    }

    #[test]
    fn the_core_must_not_use_a_shell_or_the_system_crate() {
        let mut crates = valid();
        crates[0].2 = vec!["viareto-system", "viareto-platform-linux"];
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            [
                "viareto-core must not depend on viareto-platform-linux",
                "viareto-core must not depend on viareto-system",
            ]
        );
    }

    #[test]
    fn plasma_uses_the_model_without_gtk() {
        let mut crates = valid();
        let shell = crates
            .iter_mut()
            .find(|(name, _, _)| *name == "viareto-platform-kde")
            .unwrap();
        shell.2 = vec!["viareto-ui-model", "viareto-platform-linux"];
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            ["viareto-platform-kde must not depend on viareto-platform-linux"]
        );
    }

    #[test]
    fn a_shell_must_not_use_the_core_or_another_shell() {
        let mut crates = valid();
        let shell = crates
            .iter()
            .position(|(name, _, _)| *name == "viareto-platform-macos")
            .unwrap();
        crates[shell].2 = vec![
            "viareto-ui-model",
            "viareto-core",
            "viareto-platform-windows",
        ];
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            [
                "viareto-platform-macos must not depend on viareto-core",
                "viareto-platform-macos must not depend on viareto-platform-windows",
            ]
        );
    }

    #[test]
    fn a_headless_crate_must_not_reach_a_toolkit_through_another_crate() {
        let mut crates = valid();
        let system = crates
            .iter()
            .position(|(name, _, _)| *name == "viareto-system")
            .unwrap();
        crates[system].2.push("gtk4");
        let found = problems(&metadata(&crates, &["gtk4"]), licenses).unwrap();
        assert_eq!(
            found,
            [
                "viareto-cli is headless and must not reach gtk4",
                "viareto-launcher is headless and must not reach gtk4",
                "viareto-system is headless and must not reach gtk4",
            ]
        );
    }

    #[test]
    fn a_shell_may_use_a_toolkit() {
        let mut crates = valid();
        let shell = crates
            .iter()
            .position(|(name, _, _)| *name == "viareto-platform-linux")
            .unwrap();
        crates[shell].2.push("gtk4");
        assert!(
            problems(&metadata(&crates, &["gtk4"]), licenses)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_wrong_license_field_fails() {
        let mut crates = valid();
        let shell = crates
            .iter()
            .position(|(name, _, _)| *name == "viareto-platform-windows")
            .unwrap();
        crates[shell].1 = MIT;
        let found = problems(&metadata(&crates, &[]), licenses).unwrap();
        assert_eq!(
            found,
            [
                r#"viareto-platform-windows declares license "MIT", not "LicenseRef-PolyForm-Strict-1.0.0""#
            ]
        );
    }

    #[test]
    fn a_polyform_crate_needs_its_license_file_and_an_mit_crate_has_none() {
        let found = problems(&metadata(&valid(), &[]), |manifest_dir| {
            (manifest_dir.file_name()?.to_str()? == "viareto-core")
                .then(|| "MIT License".to_owned())
        })
        .unwrap();
        assert_eq!(
            found,
            [
                "viareto-core is under the root LICENSE and must not carry one of its own",
                "viareto-platform-macos has no LICENSE file in its folder",
                "viareto-platform-windows has no LICENSE file in its folder",
            ]
        );
        let found = problems(&metadata(&valid(), &[]), |manifest_dir| {
            licenses(manifest_dir).map(|_| "MIT License".to_owned())
        })
        .unwrap();
        assert_eq!(
            found,
            [
                "viareto-platform-macos's LICENSE is not the PolyForm Strict text with its notice",
                "viareto-platform-windows's LICENSE is not the PolyForm Strict text with its notice",
            ]
        );
    }
}
