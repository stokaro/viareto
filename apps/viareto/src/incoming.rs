//! Windows shares carry data, never command-line arguments. Only a batch of
//! web addresses can enter the normal click path from the share dialog.

use viareto_core::link::Link;
use viareto_core::ports::Availability;
use viareto_core::request::{Channel, Keys, Source};
use viareto_core::say;
use viareto_system::handover::Click;

#[cfg(windows)]
pub fn activation() -> Option<Result<Click, String>> {
    use viareto_core::ports::HeldKeys as _;
    use viareto_system::System;

    viareto_platform_windows::receive_share(&say!("start-share-read"), |text| {
        batch(text, &System::default().held())
    })
}

pub(crate) fn batch(text: &str, keys: &Availability<Keys>) -> Result<Click, String> {
    let invalid = || say!("start-share-links");
    let mut links = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        // The text representation has one complete URL per line. Reject a
        // mixed batch as a whole, before any of it reaches the router.
        if line.contains(char::is_whitespace) || line.contains(char::is_control) {
            return Err(invalid());
        }
        let link = Link::parse(line).map_err(|_| invalid())?;
        let Some((scheme, rest)) = line.split_once("://") else {
            return Err(invalid());
        };
        if !link.is_web()
            || !scheme.eq_ignore_ascii_case(link.url().scheme())
            || rest.starts_with(['/', '\\'])
        {
            return Err(invalid());
        }
        links.push(link.as_str().to_owned());
    }
    if links.is_empty() {
        return Err(invalid());
    }
    // The foreground window belongs to the share dialog. Do not assign
    // the click to it or trust a sender name supplied in the text.
    let sender = Source::Unknown(say!("sender-unnamed"));
    let mut click = Click::new(links, keys, sender, None).awaited(true);
    click.channel = Channel::Share;
    Ok(click)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_share_keeps_the_order_and_the_original_addresses() {
        let keys = Availability::Available(Keys::NONE);
        let first = "https://one.example/%20?a=1&b=2";
        let last = "HTTP://two.example/тест";
        let click = batch(&format!("  {first}\r\n\r\n{last}\n"), &keys).unwrap();
        assert_eq!(click.links, [first, last]);
        assert_eq!(click.channel, Channel::Share);
        assert!(click.is_awaited);
        assert!(matches!(click.source, Source::Unknown(_)));
        assert_eq!(batch(first, &keys).unwrap().links, [first]);
    }

    #[test]
    fn no_shared_text_becomes_a_command_or_a_local_file() {
        let keys = Availability::Available(Keys::NONE);
        for bad in [
            "",
            "  \r\n\t",
            "A title",
            "https://one.example/a title",
            "https://one.example/ https://two.example/",
            "https:invalid",
            "https:redirect/?target=https://elsewhere.test/",
            "https:///triple",
            "https://example.test/a\0b",
            "viareto:open?url=https://a.example/",
            "javascript:alert(1)",
            "--resident",
            "file:///C:/test.html",
            r"C:\links.txt",
            r"\\server\links.html",
        ] {
            assert!(batch(bad, &keys).is_err(), "{bad:?}");
            if !bad.trim().is_empty() {
                let mixed = format!("https://example.com/\n{bad}");
                assert!(batch(&mixed, &keys).is_err(), "{bad:?}");
            }
        }
    }
}
