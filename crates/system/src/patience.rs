//! Questions to the system that may never be answered.

use std::sync::mpsc::channel;
use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

/// Asks one question at a time, on a thread of its own. That thread cannot be
/// ended when the system does not answer, so there is never a second one.
pub struct Patience(Mutex<Option<JoinHandle<()>>>);

impl Patience {
    pub const fn new() -> Patience {
        Patience(Mutex::new(None))
    }

    /// The answer, if it comes within `limit`. While an earlier question has
    /// none, this one is not asked, and nobody waits.
    pub fn ask<T: Send + 'static>(
        &self,
        limit: Duration,
        question: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let mut hangs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if hangs.as_ref().is_some_and(|thread| !thread.is_finished()) {
            return None;
        }
        let (say, answer) = channel();
        let work = move || {
            // Nobody listens any more when the answer is late.
            let _ = say.send(question());
        };
        let thread = Builder::new().spawn(work).ok()?;
        let answer = answer.recv_timeout(limit).ok();
        *hangs = answer.is_none().then_some(thread);
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_question_without_an_answer_holds_up_nobody() {
        const LONG: Duration = Duration::from_secs(60);
        let patience = Patience::new();
        assert_eq!(patience.ask(LONG, || 1), Some(1));
        let (free, wait) = channel::<()>();
        let hangs = move || {
            let _ = wait.recv();
            2
        };
        assert_eq!(patience.ask(Duration::from_millis(20), hangs), None);
        // The next one does not even wait.
        let start = Instant::now();
        assert_eq!(patience.ask(LONG, || 3), None);
        assert!(start.elapsed() < LONG / 2);
        // When the system has come to itself, it is asked again.
        drop(free);
        let again = (0..500).find_map(|_| {
            std::thread::sleep(Duration::from_millis(10));
            patience.ask(LONG, || 4)
        });
        assert_eq!(again, Some(4));
    }
}
