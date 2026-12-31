//! The 14 days with everything. The store has the date on which they began, and
//! no setting has it: starting Viareto again or restoring the settings must
//! never begin another period.

use std::time::{Duration, SystemTime};

use super::Edition;

pub(crate) const LENGTH: Duration = Duration::from_hours(14 * 24);

/// The date is from a computer of the store. A clock here that is slow by less
/// than this must not end the period in the moment in which it begins.
const SLOW: Duration = Duration::from_hours(24);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Trial {
    /// Not begun, as far as the store has said.
    #[default]
    Unused,
    Active {
        start: SystemTime,
        end: SystemTime,
    },
    Ended,
}

/// Only events of the current account.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    /// The original date, also from a restart without a network.
    Verified(SystemTime),
    Check,
}

impl Trial {
    pub fn deadline(self) -> Option<SystemTime> {
        match self {
            Self::Active { end, .. } => Some(end),
            _ => None,
        }
    }

    fn step(self, event: Event, now: SystemTime) -> Self {
        let check = |start: SystemTime| match start.checked_add(LENGTH) {
            Some(end) if now < end && start <= now + SLOW => Self::Active { start, end },
            _ => Self::Ended,
        };
        match (self, event) {
            (Self::Ended, _) => Self::Ended,
            // A repeated receipt cannot give a period another beginning.
            (Self::Active { start, .. }, _) | (Self::Unused, Event::Verified(start)) => {
                check(start)
            }
            (Self::Unused, Event::Check) => self,
        }
    }
}

impl Edition {
    /// Nothing to say with a purchase: it counts, whatever the trial does.
    pub fn trial(self) -> Trial {
        match self {
            Self::Store { free: true, trial } => trial,
            _ => Trial::Unused,
        }
    }

    pub fn step(self, event: Event, now: SystemTime) -> Self {
        match self {
            Self::Full => Self::Full,
            Self::Store { free, trial } => Self::Store {
                free,
                trial: trial.step(event, now),
            },
        }
    }

    pub fn purchased(self, owns: bool) -> Self {
        match self {
            Self::Full => Self::Full,
            Self::Store { trial, .. } => Self::Store { trial, free: !owns },
        }
    }
}
