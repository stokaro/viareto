//! Calls the one Swift purchase adapter linked into this edition.

use std::cell::OnceCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use block2::{DynBlock, RcBlock};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, NSObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSInteger, NSString};

use crate::store::{Heard, Wish};

type Hear = Rc<dyn Fn(Heard)>;
type Tell = dyn Fn(NSInteger, *mut NSString, f64);

struct Shop {
    hear: Hear,
    /// `None` in a program without the adapter.
    adapter: Option<Retained<NSObject>>,
}

thread_local! {
    static SHOP: OnceCell<Shop> = const { OnceCell::new() };
}

/// The numbers are those of `News` in the adapter.
fn heard(kind: NSInteger, text: Option<String>, at: f64) -> Option<Heard> {
    Some(match kind {
        0 | 1 => Heard::Access {
            owns: kind == 1,
            trial: moment(at),
        },
        2 => Heard::Price(text?),
        3 => Heard::NoPrice(text),
        4 => Heard::Done,
        5 => Heard::Canceled,
        6 => Heard::Approval,
        7 => Heard::Nothing,
        8 => Heard::Failed(text),
        _ => return None,
    })
}

/// Seconds since 1970. No trial has begun at zero or before.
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
    let adapter = AnyClass::get(c"ViaretoStore").and_then(|class| {
        let tell: &DynBlock<Tell> = &tell;
        // SAFETY: the class is ours. `initWithTell:` takes a block with these
        // three arguments, copies it, and calls it on the main thread only.
        unsafe {
            let new: Allocated<NSObject> = msg_send![class, alloc];
            msg_send![new, initWithTell: tell]
        }
    });
    SHOP.with(|shop| {
        // A second call changes nothing: the first listener stays.
        let _ = shop.set(Shop { hear, adapter });
    });
}

pub fn ask(wish: Wish, _: MainThreadMarker) {
    SHOP.with(|shop| {
        let Some(shop) = shop.get() else { return };
        let Some(adapter) = &shop.adapter else {
            (shop.hear)(match wish {
                Wish::Price => Heard::NoPrice(None),
                _ => Heard::Failed(None),
            });
            return;
        };
        // SAFETY: each method of the adapter takes nothing, returns nothing
        // and belongs to the main thread, which the marker proves.
        unsafe {
            match wish {
                Wish::Price => msg_send![adapter, askForPrice],
                Wish::Trial => msg_send![adapter, startTrial],
                Wish::Buy => msg_send![adapter, buy],
                Wish::Restore => msg_send![adapter, restore],
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_a_trial_and_anything_else_is_none() {
        let trial = |at| heard(0, None, at);
        let access = |trial| Some(Heard::Access { owns: false, trial });
        let day = UNIX_EPOCH + Duration::from_secs(86_400);
        assert_eq!(trial(86_400.0), access(Some(day)));
        for none in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX] {
            assert_eq!(trial(none), access(None), "{none}");
        }
    }

    #[test]
    fn a_program_without_the_adapter_sells_nothing_and_says_so() {
        let said = Rc::new(std::cell::RefCell::new(Vec::new()));
        let to = Rc::clone(&said);
        open(move |heard| to.borrow_mut().push(heard));
        assert!(said.borrow().is_empty());
        SHOP.with(|shop| assert!(shop.get().unwrap().adapter.is_none()));
        assert_eq!(heard(2, None, 0.0), None);
        assert_eq!(heard(9, None, 0.0), None);
    }
}
