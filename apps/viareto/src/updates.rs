//! New versions of the edition from the website, as the menu and General show
//! them. The updater of the shell looks for them, shows what is new and asks
//! the user. A store brings its own, so no other edition has this.

use std::time::SystemTime;

/// What the user asks the updater for, in the menu, in General or in a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Opens the window of the updater: with a new version, or without one.
    Check,
    /// Whether it looks by itself from now on.
    Automatic(bool),
}

/// What the updater says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// How it looks now, and when it did so the last time.
    Checks {
        automatic: bool,
        last: Option<SystemTime>,
    },
    /// It has found this version by itself and has not shown it.
    Available(String),
    /// The user has seen that version, or there is none any more.
    Settled,
    /// Why it cannot look for anything.
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Updates {
    pub automatic: bool,
    pub last: Option<SystemTime>,
    pub available: Option<String>,
    pub problem: Option<String>,
}

impl Updates {
    pub fn hear(&mut self, news: News) {
        match news {
            News::Checks { automatic, last } => {
                self.automatic = automatic;
                self.last = last;
            }
            News::Available(version) => self.available = Some(version),
            News::Settled => self.available = None,
            News::Failed(why) => self.problem = Some(why),
        }
    }
}
