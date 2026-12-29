//! A store test gets the trial's original start from a verified transaction.
//! Keep it separate from settings. Reopening Viareto and restoring settings
//! must never start a fresh period.

use std::time::{Duration, SystemTime};

use super::Edition;

pub(crate) const LENGTH: Duration = Duration::from_hours(14 * 24);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Trial {
    #[default]
    Unknown,
    /// The one-time price comes from the store fixture in its own currency.
    Available(&'static str),
    Waiting(&'static str),
    Active {
        start: SystemTime,
        end: SystemTime,
    },
    Ended,
}

/// Only events of the current account. A confirmed change of account starts
/// a fresh preview and invalidates the previous listener.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    Offer(&'static str),
    Request,
    Canceled,
    /// The original verified transaction, including on an offline restart.
    Verified(SystemTime),
    Revoked,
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
        match (self, event) {
            (Self::Ended, _) | (_, Event::Revoked) => Self::Ended,
            (Self::Active { start, end }, _) => {
                // A late offer, a repeated receipt or a clock moving back
                // past the start cannot reset the original term.
                if (start..end).contains(&now) {
                    self
                } else {
                    Self::Ended
                }
            }
            (_, Event::Verified(start)) => match start.checked_add(LENGTH) {
                Some(end) if (start..end).contains(&now) => Self::Active { start, end },
                _ => Self::Ended,
            },
            (Self::Unknown | Self::Available(_), Event::Offer(price))
                if !price.trim().is_empty() =>
            {
                Self::Available(price)
            }
            (Self::Available(price), Event::Request) => Self::Waiting(price),
            (Self::Waiting(price), Event::Canceled) => Self::Available(price),
            _ => self,
        }
    }
}

impl Edition {
    pub fn trial(self) -> Trial {
        match self {
            Self::Store { free: true, trial } => trial,
            _ => Trial::Unknown,
        }
    }

    pub fn step(self, event: Event, now: SystemTime) -> Self {
        match self {
            Self::Full => Self::Full,
            Self::Store { free: false, .. } if matches!(event, Event::Request) => self,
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
