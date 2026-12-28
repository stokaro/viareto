//! Apps that a relative of Chromium made from a page.
//!
//! The browser starts them with switches. This module only reads and writes
//! text, so its tests run on every system.

#[cfg(any(windows, test))]
use viareto_core::browsers::{WEB_APP, WEB_APP_PAGE};
use viareto_core::link::Link;
use viareto_core::ports::PortError;

/// For a link of another site the browser would show the first page of the
/// app, and the link would be lost.
pub fn takes(first_page: &Link, link: &Link) -> Result<(), PortError> {
    let site = first_page.url().origin();
    if link.url().origin() == site {
        return Ok(());
    }
    Err(PortError::new(viareto_core::say!(
        "web-app-site",
        site = site.unicode_serialization()
    )))
}

/// What the shortcut of an app on Windows says about it.
#[cfg(any(windows, test))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shortcut {
    /// The switches that choose the profile and the app.
    switches: Vec<String>,
    /// Edge writes it, Chrome does not.
    first_page: Option<Link>,
}

#[cfg(any(windows, test))]
impl Shortcut {
    /// `None` when these are not the arguments of an app from a page.
    pub fn read(arguments: &str) -> Option<Shortcut> {
        /// The page that the shortcut opens.
        const FIRST_PAGE: &str = "--app-url=";
        /// Where the app was started from.
        const SOURCE: &str = "--app-launch-source=";
        let mut switches = crate::registered::arguments_of(arguments);
        if !switches.iter().any(|word| word.starts_with(WEB_APP)) {
            return None;
        }
        let first_page = switches
            .iter()
            .find_map(|word| Link::parse(word.strip_prefix(FIRST_PAGE)?).ok());
        switches.retain(|word| !word.starts_with(FIRST_PAGE) && !word.starts_with(SOURCE));
        Some(Shortcut {
            switches,
            first_page,
        })
    }

    /// Opens the app with its first page.
    pub fn start(&self) -> Vec<String> {
        self.switches.clone()
    }

    /// Opens one page in the app.
    pub fn open(&self, link: &Link) -> Result<Vec<String>, PortError> {
        if !link.is_web() {
            return Err(PortError::new(viareto_core::say!("web-app-web")));
        }
        if let Some(first_page) = &self.first_page {
            takes(first_page, link)?;
        }
        let mut arguments = self.start();
        arguments.push(format!("{WEB_APP_PAGE}{link}"));
        Ok(arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Link {
        Link::parse(text).unwrap()
    }

    #[test]
    fn a_shortcut_of_edge_says_which_site_the_app_is_for() {
        let app = Shortcut::read(
            " --profile-directory=\"Profile 2\" --app-id=abc \
             --app-url=https://chat.example/app/ --app-launch-source=4",
        )
        .unwrap();
        let start = ["--profile-directory=Profile 2", "--app-id=abc"];
        assert_eq!(app.start(), start);
        let page = "--app-launch-url-for-shortcuts-menu-item=https://chat.example/x?a=\"b c\"";
        assert_eq!(
            app.open(&link("https://chat.example/x?a=\"b c\"")).unwrap(),
            [start[0], start[1], page]
        );
        for elsewhere in ["https://www.chat.example/app/", "http://chat.example/app/"] {
            let error = app.open(&link(elsewhere)).unwrap_err();
            assert_eq!(error.0, "it opens only pages of https://chat.example");
        }
    }

    #[test]
    fn a_shortcut_of_chrome_does_not_name_the_site() {
        let app = Shortcut::read("--profile-directory=Default --app-id=abc").unwrap();
        assert!(app.open(&link("https://chat.example/")).is_ok());
        assert!(app.open(&link("mailto:a@chat.example")).is_err());
    }

    #[test]
    fn another_shortcut_is_no_app_from_a_page() {
        for arguments in [
            "",
            "--profile-directory=Default",
            "https://a.example/?--app-id=x",
        ] {
            assert_eq!(Shortcut::read(arguments), None, "{arguments}");
        }
    }
}
