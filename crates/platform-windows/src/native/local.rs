//! Values that stay on the thread of the windows.

use std::mem::ManuallyDrop;
use std::thread::{self, ThreadId};

/// Holds a value for the thread that made it. The handlers of WinUI have to
/// be fit for any thread, though it calls them on the one of the window.
pub struct Local<T> {
    value: ManuallyDrop<T>,
    thread: ThreadId,
}

// SAFETY: the value is reached only on its own thread, see `get` and `drop`.
unsafe impl<T> Send for Local<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for Local<T> {}

impl<T> Local<T> {
    pub fn new(value: T) -> Local<T> {
        Local {
            value: ManuallyDrop::new(value),
            thread: thread::current().id(),
        }
    }

    /// Nothing on another thread.
    pub fn get(&self) -> Option<&T> {
        (thread::current().id() == self.thread).then_some(&*self.value)
    }
}

impl<T> Drop for Local<T> {
    fn drop(&mut self) {
        // Another thread leaves the value where it is.
        if thread::current().id() == self.thread {
            // SAFETY: nobody uses the value after this.
            unsafe { ManuallyDrop::drop(&mut self.value) };
        }
    }
}
