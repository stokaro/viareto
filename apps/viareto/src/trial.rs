//! Both Mac editions count 14 days from the original start. StoreKit supplies
//! the purchase date and the download keeps the start in local preferences.
//! Importing or resetting routing settings must never begin another period.

use std::time::{Duration, SystemTime};

use super::Edition;

pub(crate) const LENGTH: Duration = Duration::from_hours(14 * 24);

/// Allow for a difference between the store's clock and this computer.
/// The direct adapter also checks its local date before reporting it.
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
