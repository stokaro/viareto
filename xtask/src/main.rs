//! Portable development commands for the Viareto workspace.

mod bundle;
mod capture;
mod container;
mod extension;
mod layers;
mod listing;
mod notices;
mod package;
mod paddle;
mod policies;
mod runtime;
mod shortcuts;
mod skills;
mod sparkle;
mod storekit;
mod suffixes;
mod texts;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// With every feature, because some tests need the fakes of another crate or
/// a shell without a screen.
const TESTS: &[&str] = &["test", "--workspace", "--all-targets", "--all-features"];

const HELP: &str = "Viareto workspace tooling

Usage: cargo xtask <command> [options]

  check        Check formatting, dependency layers, the parity page, the templates for
               administrators, the skills for agents, the texts, the licenses of the dependencies,
               Clippy, tests and builds
  layers       Check workspace layering, licenses and headless core/CLI dependencies
  parity       Check that docs/parity.md matches the feature ledger
  parity-sync  Regenerate docs/parity.md from the feature ledger
  policies     Check that release/policies and the table in docs/managed-settings.md match
               the policies
  policies-sync
               Regenerate them
  skills       Check the skills for coding agents and their entry points
  skills-sync  Write the entry points of the skills
  texts        Compare the texts of the interface with the code, and list what a language is missing
  notices      Check that licenses/dependencies.md matches the dependencies
  notices-sync Regenerate licenses/dependencies.md (needs cargo-about)
  suffixes-sync Take over a downloaded Public Suffix List
  build        Build the workspace with the committed dependency lockfile
  test         Run workspace tests (requires a runnable target)
  bundle       Make Viareto.app for development in target/bundle (macOS only)
  sandbox      Build and check the App Sandbox variant in target/sandbox (macOS only)
  store-app    The same with the free mode and the purchase of the Mac App Store, in
               target/store (macOS only)
  package      Make the packages for users in target/package
  msix         Make and check an unsigned MSIX in target/msix for development (Windows only)
  verify-package
               Install, use and remove them: on Linux in containers (needs docker), on macOS
               and Windows on this machine, which nobody may use then
  gui-capture  Take pictures of the windows into target/gui-capture: on Linux on the desktops
               of new containers (needs docker), on Windows on this screen, which nobody may
               use, with a check of the windows by Axe.Windows
  winget       Fill the files for winget from the installers in target/package
  paddle-package
               Build and check the universal direct-download disk image on macOS
  update-feed  Sign the update feed for that image, and write what the website needs
  store-package
               Make the package for the Mac App Store in target/package/mac-app-store
  listing      Check the texts and pictures for the page of the Mac App Store
  listing-pictures
               Take these pictures again (macOS only, with a desktop that is not locked)
  extension    Make the store packages of the browser extension in target/extension
  windows-runtime
               Bring the WinUI files for the Windows shell to target/windows-runtime
  ci-matrix    Print the native target/runner matrix from release/targets.json

check/build/test/bundle/sandbox/store-app: [--target TARGET] [--release]
package/verify-package/windows-runtime/msix: [--target TARGET]
Other commands take no options.

Cross-compilation requires an installed target and its toolchain; test requires
a native target or a configured runner.";

#[derive(Debug, Default)]
struct Options {
    target: Option<String>,
    release: bool,
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let Some(command) = args.next() else {
        println!("{HELP}");
        return Ok(());
    };
    let command = command.to_str().unwrap_or("").to_owned();
    if matches!(command.as_str(), "--help" | "-h" | "help") {
        println!("{HELP}");
        return Ok(());
    }
    let options = parse_options(args)?;
    let takes_profile = matches!(
        command.as_str(),
        "check" | "build" | "test" | "bundle" | "sandbox" | "store-app"
    );
    let takes_target = takes_profile
        || matches!(
            command.as_str(),
            "package" | "verify-package" | "windows-runtime" | "msix"
        );
    if (options.release && !takes_profile) || (options.target.is_some() && !takes_target) {
        return Err(format!("{command} does not take these options").into());
    }
    let root = workspace_root()?;
    match command.as_str() {
        "check" => check(&root, &options),
        "layers" => layers::check(&root),
        "parity" => parity(&root, false),
        "parity-sync" => parity(&root, true),
        "policies" => policies::policies(&root, false),
        "policies-sync" => policies::policies(&root, true),
        "skills" => skills::skills(&root, false),
        "skills-sync" => skills::skills(&root, true),
        "texts" => texts::check(&root),
        "notices" => notices::check(&root),
        "notices-sync" => notices::sync(&root),
        "build" => cargo(&root, &options, &["build", "--workspace", "--all-targets"]),
        "test" => test(&root, &options),
        "bundle" => bundle::bundle(&root, &options, bundle::Edition::Standard),
        "sandbox" => bundle::bundle(&root, &options, bundle::Edition::Sandbox),
        "store-app" => bundle::bundle(&root, &options, bundle::Edition::Store),
        "package" => package::package(&root, &options),
        "store-package" => package::store(&root),
        "paddle-package" => package::paddle(&root),
        "update-feed" => package::update_feed(&root),
        "listing" => listing::check(&root),
        "listing-pictures" => listing::pictures(&root),
        "msix" => package::msix(&root, &options),
        "verify-package" => package::verify(&root, &options),
        "gui-capture" => capture::capture(&root),
        "winget" => package::winget(&root),
        "extension" => extension::extension(&root),
        "windows-runtime" => runtime::runtime(&root, &options),
        "suffixes-sync" => suffixes::sync(&root),
        "ci-matrix" => ci_matrix(&root),
        other => Err(format!("unknown command {other:?}; try cargo xtask --help").into()),
    }
}

fn parse_options(mut args: impl Iterator<Item = OsString>) -> Result<Options> {
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--target") => {
                let target = args.next().ok_or("--target needs a target triple")?;
                let target = target.into_string().map_err(|_| "--target is not UTF-8")?;
                if target.is_empty() || target.starts_with('-') {
                    return Err("--target needs a target triple".into());
                }
                options.target = Some(target);
            }
            Some("--release") => options.release = true,
            _ => return Err(format!("unknown option {arg:?}").into()),
        }
    }
    Ok(options)
}

fn workspace_root() -> Result<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().ok_or("xtask has no parent folder")?;
    Ok(root.to_path_buf())
}

/// Where Cargo puts what it builds.
fn target_folder(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |folder| root.join(folder))
}

fn check(root: &Path, options: &Options) -> Result<()> {
    run(root, cargo_command().args(["fmt", "--all", "--check"]))?;
    layers::check(root)?;
    parity(root, false)?;
    policies::policies(root, false)?;
    skills::skills(root, false)?;
    texts::check(root)?;
    listing::check(root)?;
    notices::check(root)?;
    // Without the features the shells are as the user gets them, and what only
    // the tests need is not there.
    for features in [&["--all-features"][..], &[]] {
        let mut arguments = vec!["clippy", "--workspace", "--all-targets"];
        arguments.extend(features);
        arguments.extend(["--", "-D", "warnings"]);
        cargo(root, options, &arguments)?;
    }
    if is_mac(options) {
        // Clippy links nothing, so a placeholder can stand for each adapter.
        for (feature, adapter) in [
            ("mac-app-store", "VIARETO_STORE_KIT"),
            ("paddle", "VIARETO_PADDLE_ADAPTER"),
        ] {
            let arguments = [
                "clippy",
                "-p",
                "viareto",
                "--features",
                feature,
                "--",
                "-D",
                "warnings",
            ];
            let mut clippy = cargo_with_options(options, &arguments)?;
            clippy.env(adapter, "/dev/null");
            if feature == "paddle" {
                clippy
                    .env("VIARETO_SWIFT_RUNTIME", "/dev/null")
                    .env("VIARETO_SPARKLE", "/dev/null")
                    .env("VIARETO_CHECKOUT_URL", "https://checkout.example/viareto/");
            }
            run(root, &mut clippy)?;
        }
    }
    test(root, options)?;
    cargo(root, options, &["build", "--workspace", "--all-targets"])
}

fn is_mac(options: &Options) -> bool {
    options
        .target
        .as_deref()
        .map_or(cfg!(target_os = "macos"), |target| {
            target.ends_with("-apple-darwin")
        })
}

fn test(root: &Path, options: &Options) -> Result<()> {
    if !is_mac(options) {
        return cargo(root, options, TESTS);
    }
    // Cargo unifies the features of the selected packages. The desktop
    // tests exercise the sandbox, but the terminal tests need to pass
    // real arguments to browsers, just as the ordinary Mac build does.
    let mut desktop = TESTS.to_vec();
    desktop.extend(["--exclude", "viareto-cli"]);
    cargo(root, options, &desktop)?;
    cargo(
        root,
        options,
        &[
            "test",
            "-p",
            "viareto-system",
            "-p",
            "viareto-cli",
            "--all-targets",
        ],
    )
}

/// Runs a Cargo subcommand with the lockfile and the chosen target and profile.
fn cargo(root: &Path, options: &Options, args: &[&str]) -> Result<()> {
    run(root, &mut cargo_with_options(options, args)?)
}

fn cargo_with_options(options: &Options, args: &[&str]) -> Result<Command> {
    let (subcommand, rest) = args.split_first().ok_or("no cargo subcommand")?;
    let mut command = cargo_command();
    command.arg(subcommand).arg("--locked");
    if let Some(target) = &options.target {
        command.args(["--target", target]);
    }
    if options.release {
        command.arg("--release");
    }
    command.args(rest);
    Ok(command)
}

fn cargo_command() -> Command {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    // These are private inputs from the selected bundle builder. A shell's
    // environment must never choose an adapter or leak it into another build.
    cargo
        .env_remove("VIARETO_APP_INTENTS")
        .env_remove("VIARETO_SWIFT_RUNTIME")
        .env_remove("VIARETO_STORE_KIT")
        .env_remove("VIARETO_PADDLE_ADAPTER");
    cargo
}

fn run(root: &Path, command: &mut Command) -> Result<()> {
    let status = command.current_dir(root).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{:?} failed with {status}", command.get_program()).into())
    }
}

fn git(root: &Path, arguments: &[&str]) -> Result<String> {
    read(
        Command::new("git")
            .current_dir(root)
            .env("TZ", "UTC")
            .args(arguments),
    )
}

/// What a program prints, without the last end of a line.
fn read(command: &mut Command) -> Result<String> {
    let output = command
        .output()
        .map_err(|error| format!("{:?}: {error}", command.get_program()))?;
    if !output.status.success() {
        return Err(format!(
            "{:?} failed with {}: {}",
            command.get_program(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(output.stdout)?.trim_end().to_owned())
}

/// Compares `docs/parity.md` with the ledger the command-line program
/// prints, or writes the page when `write` is set. The program is built for
/// the host, whatever target the rest of the check uses.
/// What the command-line program prints, with one line break at the end.
fn cli(root: &Path, arguments: &[&str]) -> Result<String> {
    let output = cargo_command()
        .current_dir(root)
        .args([
            "run",
            "--locked",
            "--quiet",
            "--package",
            "viareto-cli",
            "--",
        ])
        .args(arguments)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "viareto-cli {} failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let text = String::from_utf8(output.stdout)?.replace("\r\n", "\n");
    Ok(format!("{}\n", text.trim_end()))
}

fn parity(root: &Path, write: bool) -> Result<()> {
    let generated = cli(root, &["features", "--markdown"])?;
    let path = root.join("docs").join("parity.md");
    if write {
        std::fs::write(&path, generated)?;
        println!("wrote {}", path.display());
        return Ok(());
    }
    let committed = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .replace("\r\n", "\n");
    if committed == generated {
        Ok(())
    } else {
        Err(
            "docs/parity.md does not match crates/core/src/catalog.rs; run cargo xtask parity-sync"
                .into(),
        )
    }
}

fn ci_matrix(root: &Path) -> Result<()> {
    let path = root.join("release").join("targets.json");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("{}", matrix(&text)?);
    Ok(())
}

/// The `strategy.matrix` value of the native CI job, on one line.
fn matrix(targets_json: &str) -> Result<String> {
    let document: serde_json::Value = serde_json::from_str(targets_json)?;
    let targets = document["targets"]
        .as_array()
        .ok_or("release/targets.json has no targets array")?;
    let mut include = Vec::new();
    for entry in targets {
        let target = entry["target"].as_str().ok_or("a target has no triple")?;
        let runner = entry["runner"]
            .as_str()
            .ok_or_else(|| format!("{target} has no runner"))?;
        include.push(serde_json::json!({ "target": target, "runner": runner }));
    }
    if include.is_empty() {
        return Err("release/targets.json lists no target".into());
    }
    Ok(serde_json::json!({ "include": include }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<Options> {
        parse_options(args.iter().map(OsString::from))
    }

    #[test]
    fn options_take_a_target_and_a_profile() {
        let parsed = options(&["--target", "x86_64-pc-windows-msvc", "--release"]).unwrap();
        assert_eq!(parsed.target.as_deref(), Some("x86_64-pc-windows-msvc"));
        assert!(parsed.release);
    }

    #[test]
    fn a_target_without_a_triple_is_refused() {
        assert!(options(&["--target"]).is_err());
        assert!(options(&["--target", "--release"]).is_err());
        assert!(options(&["--verbose"]).is_err());
    }

    #[test]
    fn the_matrix_names_each_target_and_runner() {
        let line = matrix(
            r#"{"targets":[{"target":"aarch64-apple-darwin","runner":"macos-15","archive":"zip"}]}"#,
        )
        .unwrap();
        assert_eq!(
            line,
            r#"{"include":[{"runner":"macos-15","target":"aarch64-apple-darwin"}]}"#
        );
    }

    #[test]
    fn a_matrix_without_targets_or_runners_is_refused() {
        assert!(matrix(r#"{"targets":[]}"#).is_err());
        assert!(matrix(r#"{"targets":[{"target":"aarch64-apple-darwin"}]}"#).is_err());
        assert!(matrix("{}").is_err());
    }

    #[test]
    fn the_committed_targets_form_a_matrix() {
        let root = workspace_root().unwrap();
        let text = std::fs::read_to_string(root.join("release").join("targets.json")).unwrap();
        let line = matrix(&text).unwrap();
        assert!(line.contains("x86_64-unknown-linux-gnu"));
        assert!(line.contains("aarch64-pc-windows-msvc"));
    }
}
