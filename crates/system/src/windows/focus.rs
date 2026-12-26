//! The focus sessions of Windows 11, which the user starts in the app Clock
//! or below the calendar. Windows 10 has none.

use std::sync::mpsc::channel;
use std::thread;

use windows::Foundation::TypedEventHandler;
use windows::UI::Shell::FocusSessionManager;

fn manager() -> Option<FocusSessionManager> {
    // Without the class the question itself fails.
    if !FocusSessionManager::IsSupported().unwrap_or(false) {
        return None;
    }
    FocusSessionManager::GetDefault().ok()
}

/// Whether a session is on. `None` when this Windows has no sessions.
pub fn session() -> Option<bool> {
    manager()?.IsFocusActive().ok()
}

/// Tells whether a session is on, now and whenever that changes.
pub fn watch_focus_sessions(tell: impl Fn(bool) + Send + 'static) {
    thread::spawn(move || {
        let Some(manager) = manager() else { return };
        let (sender, changes) = channel();
        let handler = TypedEventHandler::new(move |_, _| {
            // Nobody waits for it any more when this fails.
            let _ = sender.send(());
            Ok(())
        });
        if let Err(why) = manager.IsFocusActiveChanged(&handler) {
            eprintln!("viareto: Windows does not tell about focus sessions: {why}");
            return;
        }
        let mut last = None;
        loop {
            let is_on = manager.IsFocusActive().unwrap_or(false);
            if last.replace(is_on) != Some(is_on) {
                tell(is_on);
            }
            if changes.recv().is_err() {
                return;
            }
        }
    });
}
