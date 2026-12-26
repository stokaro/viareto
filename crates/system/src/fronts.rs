//! Which apps were in front lately, for the destination that is the browser
//! used last.
//!
//! The systems tell about every change, and nobody asks them again and again.
//! What they tell stays in the memory of this process.

use std::sync::{Mutex, MutexGuard, PoisonError};

use viareto_core::ports::Availability;
#[cfg(any(test, not(target_os = "macos")))]
use viareto_core::ports::PortError;

/// More apps than anybody uses between two looks at a browser.
const MOST: usize = 64;

/// The owners of the windows that were in front, in the words of the system.
pub struct Fronts<T>(Mutex<State<T>>);

enum State<T> {
    /// Only the application that stays running looks.
    Idle,
    /// The last one comes first.
    Seen(Vec<T>),
    // The notifications of macOS cannot fail.
    #[cfg(any(test, not(target_os = "macos")))]
    Failed(String),
}

impl<T: Clone + PartialEq> Fronts<T> {
    pub const fn new() -> Fronts<T> {
        Fronts(Mutex::new(State::Idle))
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From now on somebody calls [`Fronts::note`].
    pub fn begin(&self) {
        *self.state() = State::Seen(Vec::new());
    }

    /// The system does not tell, or it has stopped to.
    #[cfg(any(test, not(target_os = "macos")))]
    pub fn end(&self, why: &PortError) {
        *self.state() = State::Failed(why.to_string());
    }

    pub fn note(&self, owner: T) {
        if let State::Seen(owners) = &mut *self.state() {
            owners.retain(|other| *other != owner);
            owners.insert(0, owner);
            owners.truncate(MOST);
        }
    }

    pub fn get(&self) -> Availability<Vec<T>> {
        match &*self.state() {
            State::Idle => Availability::unavailable(
                "only the Viareto that stays open sees which browser was in front",
            ),
            State::Seen(owners) => Availability::Available(owners.clone()),
            #[cfg(any(test, not(target_os = "macos")))]
            State::Failed(why) => Availability::Unavailable(why.clone().into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_one_comes_first() {
        let fronts = Fronts::new();
        fronts.note(0);
        assert!(fronts.get().available().is_none());
        fronts.begin();
        assert_eq!(fronts.get(), Availability::Available(vec![]));
        for owner in [1, 2, 3, 1, 1] {
            fronts.note(owner);
        }
        assert_eq!(fronts.get(), Availability::Available(vec![1, 3, 2]));
        (0..100).for_each(|owner| fronts.note(owner));
        let all = fronts.get().available().unwrap();
        assert_eq!((all.len(), all[0]), (MOST, 99));
        fronts.end(&PortError::new("the display is gone"));
        assert_eq!(
            fronts.get(),
            Availability::unavailable("the display is gone")
        );
        // Nobody notes anything that comes late.
        fronts.note(5);
        assert!(fronts.get().available().is_none());
    }
}
