//! Tells when another app may have become the default browser, or Viareto
//! again. Who it is says [`Registration::status`].
//!
//! [`Registration::status`]: viareto_core::ports::Registration::status

#[cfg(any(test, target_os = "macos"))]
use std::thread;
#[cfg(any(test, target_os = "macos"))]
use std::time::Duration;

use viareto_core::ports::PortError;

/// Waits for changes on a thread of its own.
pub trait RoleChanges {
    /// Waits until the answer may be another one. What changed while nobody
    /// waited counts too.
    fn wait(&mut self) -> Result<(), PortError>;
}

/// For a system that tells nobody: looks again and again.
#[cfg(any(test, target_os = "macos"))]
pub struct Poll<T, F> {
    last: T,
    look: F,
    every: Duration,
}

#[cfg(any(test, target_os = "macos"))]
impl<T: PartialEq, F: Fn() -> T> Poll<T, F> {
    pub fn new(every: Duration, look: F) -> Poll<T, F> {
        Poll {
            last: look(),
            look,
            every,
        }
    }
}

#[cfg(any(test, target_os = "macos"))]
impl<T: PartialEq, F: Fn() -> T> RoleChanges for Poll<T, F> {
    fn wait(&mut self) -> Result<(), PortError> {
        loop {
            let now = (self.look)();
            if now != self.last {
                self.last = now;
                return Ok(());
            }
            thread::sleep(self.every);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_change_ends_the_wait() {
        let count = Cell::new(0);
        let look = || {
            count.set(count.get() + 1);
            count.get() / 4
        };
        let mut poll = Poll::new(Duration::ZERO, look);
        poll.wait().unwrap();
        assert_eq!(count.get(), 4);
        poll.wait().unwrap();
        assert_eq!(count.get(), 8);
    }
}
