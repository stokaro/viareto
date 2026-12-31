//! Runs a script of the user outside the App Sandbox.
//! <https://developer.apple.com/documentation/foundation/nsuserunixtask>
//!
//! - The system calls the handler once, on a thread of its own. The handler
//!   owns what it uses, and the block lives as long as the system keeps it.
//! - The script has ended when the handler runs. The program that it has
//!   started goes on.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::AnyThread as _;
use objc2_foundation::{NSArray, NSError, NSString, NSURL, NSUserUnixTask};

/// How a script went.
#[derive(Debug, Eq, PartialEq)]
pub enum Ended {
    Well,
    /// It has not ended yet. What it had to do can be done already.
    NotYet,
}

/// Runs the script and waits for its end. An error means that it did not start
/// or has failed.
pub fn run(script: &Path, arguments: &[String], patience: Duration) -> Result<Ended, String> {
    let text = |error: &NSError| error.localizedDescription().to_string();
    let url = NSURL::fileURLWithPath(&NSString::from_str(&script.to_string_lossy()));
    let task = NSUserUnixTask::initWithURL_error(NSUserUnixTask::alloc(), &url)
        .map_err(|error| text(&error))?;
    let arguments: Vec<_> = arguments
        .iter()
        .map(|argument| NSString::from_str(argument))
        .collect();
    let arguments = NSArray::from_retained_slice(&arguments);
    let (tell, end) = mpsc::channel();
    let handler = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes null or an error that lives for the call.
        let error = unsafe { error.as_ref() }.map(text);
        // Nobody listens any more after the patience is over.
        let _ = tell.send(error);
    });
    // SAFETY: the array holds strings only. The handler takes what the
    // declaration says and may run on any thread: it owns a sender.
    unsafe {
        task.executeWithArguments_completionHandler(
            Some(&arguments),
            RcBlock::as_ptr(&handler).cast(),
        );
    }
    match end.recv_timeout(patience) {
        Ok(None) => Ok(Ended::Well),
        Ok(Some(error)) => Err(error),
        Err(_) => Ok(Ended::NotYet),
    }
}
