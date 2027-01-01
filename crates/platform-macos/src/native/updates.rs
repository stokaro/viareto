//! Calls the Swift adapter for Sparkle, which only the direct download has.

use std::cell::OnceCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use block2::{DynBlock, RcBlock};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, Bool, NSObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSInteger, NSString};

use super::{picker, window};
use crate::updates::{Heard, Wish};

type Hear = Rc<dyn Fn(Heard)>;
type Tell = dyn Fn(NSInteger, *mut NSString, f64);

struct Updater {
    hear: Hear,
    /// `None` in a program without the adapter.
    adapter: Option<Retained<NSObject>>,
}

thread_local! {
    static UPDATER: OnceCell<Updater> = const { OnceCell::new() };
}

/// The numbers are those of `News` in the adapter.
fn heard(kind: NSInteger, text: Option<String>, at: f64) -> Option<Heard> {
    Some(match kind {
        0 | 1 => Heard::Checks {
            automatic: kind == 1,
            last: moment(at),
        },
        2 => Heard::Available(text?),
        3 => Heard::Settled,
        4 => Heard::Failed(text.unwrap_or_default()),
        _ => return None,
    })
}

/// Seconds since 1970. There was no check at zero or before.
fn moment(at: f64) -> Option<SystemTime> {
    let since = Duration::try_from_secs_f64(at).ok()?;
    (!since.is_zero()).then(|| UNIX_EPOCH.checked_add(since))?
}

pub fn open(hear: impl Fn(Heard) + 'static) {
    let hear: Hear = Rc::new(hear);
    let to = Rc::clone(&hear);
    let tell = RcBlock::new(move |kind: NSInteger, text: *mut NSString, at: f64| {
        // SAFETY: the adapter passes a string that lives as long as the call,
        // or null.
        let text = unsafe { text.as_ref() }.map(NSString::to_string);
        if let Some(heard) = heard(kind, text, at) {
            to(heard);
        }
    });
    // A question about a link is open. Nothing may come between it and the
    // user, least of all the end of the program.
    let busy = RcBlock::new(|| Bool::new(picker::is_open() || window::has_waiting_links()));
    let adapter = AnyClass::get(c"ViaretoUpdates").and_then(|class| {
        let tell: &DynBlock<Tell> = &tell;
        let busy: &DynBlock<dyn Fn() -> Bool> = &busy;
        // SAFETY: the class is ours. `initWithBusy:tell:` takes blocks with
        // these arguments, copies them, and calls them on the main thread only.
        unsafe {
            let new: Allocated<NSObject> = msg_send![class, alloc];
            msg_send![new, initWithBusy: busy, tell: tell]
        }
    });
    UPDATER.with(|updater| {
        // A second call changes nothing: the first listener stays.
        let _ = updater.set(Updater { hear, adapter });
    });
}

pub fn ask(wish: Wish, _: MainThreadMarker) {
    UPDATER.with(|updater| {
        let Some(updater) = updater.get() else { return };
        let Some(adapter) = &updater.adapter else {
            (updater.hear)(Heard::Failed("this build has no updater".into()));
            return;
        };
        // SAFETY: both methods of the adapter return nothing and belong to the
        // main thread, which the marker proves. The second one takes a BOOL.
        unsafe {
            match wish {
                Wish::Check => msg_send![adapter, check],
                Wish::Automatic(on) => msg_send![adapter, setAutomatic: Bool::new(on)],
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_the_adapter_have_their_meaning() {
        let day = UNIX_EPOCH + Duration::from_secs(86_400);
        let checks = |automatic, last| Some(Heard::Checks { automatic, last });
        assert_eq!(heard(1, None, 86_400.0), checks(true, Some(day)));
        for none in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(heard(0, None, none), checks(false, None), "{none}");
        }
        let version = Some("1.0.1".to_owned());
        assert_eq!(
            heard(2, version.clone(), 0.0),
            version.map(Heard::Available)
        );
        assert_eq!(heard(2, None, 0.0), None);
        assert_eq!(heard(3, None, 0.0), Some(Heard::Settled));
        assert_eq!(heard(5, None, 0.0), None);
    }

    #[test]
    fn a_program_without_the_adapter_says_so() {
        open(|_| {});
        UPDATER.with(|updater| assert!(updater.get().unwrap().adapter.is_none()));
    }
}
