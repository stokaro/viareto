//! Build the offline verifier. No Paddle API key or signing key on this machine.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::{Result, bundle, read, run, target_folder};

const SOURCE: &str = "crates/platform-macos/store/Paddle.swift";
const LEGACY_FIXTURE: &str = "7a66c862312b37d9109e6154bbf48264d216e2fef4e71c91fa595008ebe7d125";

// A live release must explicitly select its own trust anchor. A sandbox
// environment left over from a local check cannot supply the live key.
fn key_variable(environment: &str) -> Result<&'static str> {
    match environment {
        "sandbox" => Ok("VIARETO_LICENSE_PUBLIC_KEY"),
        "live" => Ok("VIARETO_LIVE_LICENSE_PUBLIC_KEY"),
        _ => Err("PADDLE_ENV must be live or sandbox".into()),
    }
}

/// A static page. No checkout state, credentials or URLs supplied by a buyer.
fn valid_page(page: &str, live: bool) -> bool {
    let Some(rest) = page.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    host.len() <= 253
        && host.contains('.')
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && host
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_lowercase()))
        && (!live
            || ![".example", ".invalid", ".test", ".localhost"]
                .iter()
                .any(|suffix| host.ends_with(suffix)))
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~'))
        && !path.split('/').any(|part| matches!(part, "." | ".."))
}

fn settings(environment: &str, public: &str, page: &str) -> Result<String> {
    let variable = key_variable(environment)?;
    let live = environment == "live";
    if !valid_page(page, live) {
        return Err("VIARETO_CHECKOUT_URL must be an HTTPS page without parameters".into());
    }
    if public.len() != 64
        || !public
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || public.bytes().all(|b| b == b'0')
    {
        return Err(format!("set {variable} to the 32-byte public key in lowercase hex").into());
    }
    let test_key = include_str!("../../release/paddle/fixtures.txt")
        .lines()
        .next()
        .ok_or("missing license test key")?;
    if live && (public == LEGACY_FIXTURE || public == test_key) {
        return Err("a live release cannot trust a public test fixture".into());
    }
    // Only validated literals go into Swift source. The checkout URL belongs to Rust.
    let bytes = (0..64)
        .step_by(2)
        .map(|i| format!("0x{}", &public[i..i + 2]))
        .collect::<Vec<_>>();
    Ok(format!(
        "enum Distribution {{\n    static let environment = \"{environment}\"\n    static let preference = \"ViaretoPaddle.v1.{environment}\"\n    static let publicKey: [UInt8] = [{}]\n}}\n",
        bytes.join(", ")
    ))
}

pub fn adapter(root: &Path, architecture: &str, cargo: &mut Command) -> Result<()> {
    let variable = |name| std::env::var(name).map_err(|_| format!("set {name} for paddle-package"));
    let environment = variable("PADDLE_ENV")?;
    let public = variable(key_variable(&environment)?)?;
    let page = variable("VIARETO_CHECKOUT_URL")?;
    let source = settings(&environment, &public, &page)?;
    let dir = target_folder(root)
        .join("paddle-adapter")
        .join(environment)
        .join(architecture);
    fs::create_dir_all(&dir)?;
    let config = dir.join("Distribution.swift");
    let object = dir.join("Paddle.o");
    fs::write(&config, source)?;
    let target = format!("{architecture}-apple-macosx{}", bundle::OLDEST);
    let compiler = read(Command::new("xcrun").args(["--sdk", "macosx", "--find", "swiftc"]))?;
    let toolchain = Path::new(&compiler)
        .ancestors()
        .find(|folder| folder.extension().is_some_and(|name| name == "xctoolchain"))
        .ok_or("the Swift adapter needs an Xcode toolchain")?;
    run(
        root,
        Command::new("xcrun")
            .args(["--sdk", "macosx", "swiftc", "-parse-as-library", "-O"])
            .args(["-whole-module-optimization", "-warnings-as-errors"])
            .args([
                "-module-name",
                "ViaretoPaddle",
                "-target",
                &target,
                "-emit-object",
            ])
            .arg("-o")
            .arg(&object)
            .arg(SOURCE)
            .arg(&config),
    )?;
    cargo
        .env("VIARETO_PADDLE_ADAPTER", object)
        .env(
            "VIARETO_SWIFT_RUNTIME",
            toolchain.join("usr/lib/swift/macosx"),
        )
        .env("VIARETO_CHECKOUT_URL", page);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_public_key_and_environment_go_to_swift() {
        let page = "https://checkout.example/viareto/";
        let swift = settings("sandbox", LEGACY_FIXTURE, page).unwrap();
        assert!(swift.contains("ViaretoPaddle.v1.sandbox"));
        assert!(swift.contains("0x7a, 0x66"));
        assert!(!swift.contains(page));
        for key in [
            "",
            "private",
            &"0".repeat(64),
            &LEGACY_FIXTURE.to_uppercase(),
            &"a".repeat(63),
        ] {
            assert!(settings("sandbox", key, page).is_err());
        }
        assert!(settings("production", LEGACY_FIXTURE, page).is_err());
        assert!(settings("live", LEGACY_FIXTURE, "https://stokaro.com/viareto/").is_err());
        assert!(settings("live", &"1".repeat(64), page).is_err());
    }

    #[test]
    fn published_test_keys_cannot_be_used_for_live_packages() {
        let fixtures = include_str!("../../release/paddle/fixtures.txt");
        let key = fixtures.lines().next().unwrap();
        let page = "https://viareto.com/buy";
        assert!(settings("sandbox", key, page).is_ok());
        assert!(settings("live", key, page).is_err());
        assert_ne!(
            key_variable("live").unwrap(),
            key_variable("sandbox").unwrap()
        );
        assert!(settings("live", &"12".repeat(32), page).is_ok());
    }

    #[test]
    fn checkout_is_a_fixed_web_page() {
        assert!(valid_page("https://checkout.example/viareto/", false));
        for page in [
            "http://checkout.example/",
            "https://",
            "https://a.example?user=x",
            "https://a.example/@b",
            "https://a.example/../buy",
            "https://a.example/#a",
            "https://a.example/buy\ncargo::rustc-cfg=other",
            "https://u@a.example",
            "https://a.example:8080/",
            "https://a.example/buy?token=abc",
        ] {
            assert!(!valid_page(page, false), "{page}");
        }
    }
}
