//! The look for the sender of a link on this machine. It runs while the user
//! waits for the link.

use std::time::{Duration, Instant};

use viareto_core::ports::SourceApps as _;
use viareto_system::System;

/// Much more than it takes. The usual time is printed, and it is in
/// `docs/reference/platforms.md`.
const LIMIT: Duration = Duration::from_millis(500);

#[test]
fn the_sender_is_looked_up_quickly() {
    let system = System::default();
    let mut source = system.source(None);
    let mut times: Vec<Duration> = (0..21)
        .map(|_| {
            let start = Instant::now();
            source = system.source(None);
            start.elapsed()
        })
        .collect();
    times.sort();
    println!("{source:?}: {:?}, {:?} at most", times[10], times[20]);
    assert!(times[10] < LIMIT, "{times:?}");
}
