//! Viareto among the login items of macOS.
//!
//! The system starts the bundle that asks, so only the application can do
//! this and not the command-line program. The user sees the item in System
//! Settings, under General, Login Items, and can switch it off there.

use std::path::{Path, PathBuf};

use viareto_core::ports::{AtLogin, Availability, PortError, Startup};

use super::ffi::{self, LoginStatus};

/// The bundle this program belongs to, as a login item.
#[derive(Clone, Debug)]
pub struct LoginItem {
    program: PathBuf,
}

impl LoginItem {
    pub fn new(program: PathBuf) -> LoginItem {
        LoginItem { program }
    }

    fn is_in_bundle(&self) -> bool {
        self.program
            .ancestors()
            .filter_map(Path::extension)
            .any(|extension| extension.eq_ignore_ascii_case("app"))
    }

    fn status() -> Option<AtLogin> {
        Some(match ffi::login_status()? {
            LoginStatus::Enabled => AtLogin::On,
            LoginStatus::NeedsApproval => AtLogin::Refused,
            LoginStatus::Missing => AtLogin::Off,
        })
    }
}

const TOO_OLD: &str = "starting at login needs macOS 13";
const NO_BUNDLE: &str = "only the application can start at login";

impl Startup for LoginItem {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError> {
        if !self.is_in_bundle() {
            return Ok(Availability::Unavailable(NO_BUNDLE.into()));
        }
        Ok(match LoginItem::status() {
            Some(status) => Availability::Available(status),
            None => Availability::Unavailable(TOO_OLD.into()),
        })
    }

    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError> {
        let before = match self.at_login()? {
            Availability::Available(before) => before,
            Availability::Unavailable(why) => return Err(PortError::new(why)),
        };
        // The system reports an error for a change that changes nothing.
        let result = match (on, before) {
            (true, AtLogin::Off) => ffi::register_login_item(),
            (false, AtLogin::On | AtLogin::Refused) => ffi::unregister_login_item(),
            _ => Ok(()),
        };
        let after = LoginItem::status().unwrap_or_default();
        match (on, after) {
            (true, AtLogin::Refused) => ffi::open_login_items(),
            (true, AtLogin::On) | (false, AtLogin::Off) => {}
            _ => result.map_err(PortError::new)?,
        }
        Ok(after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Nothing here changes the login items of the machine that runs it.

    #[test]
    fn a_program_without_a_bundle_cannot_start_at_login() {
        let item = LoginItem::new("/usr/local/bin/viareto".into());
        assert_eq!(
            item.at_login().unwrap(),
            Availability::Unavailable(NO_BUNDLE.into())
        );
        assert!(item.start_at_login(true).is_err());
    }

    #[test]
    fn a_bundle_that_never_asked_is_off() {
        let item = LoginItem::new("/Applications/Viareto.app/Contents/MacOS/viareto".into());
        // The system answers for the program that asks, and that is this
        // test, which has no bundle.
        assert_eq!(
            item.at_login().unwrap(),
            Availability::Available(AtLogin::Off)
        );
        assert_eq!(item.start_at_login(false).unwrap(), AtLogin::Off);
    }
}
