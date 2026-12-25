//! The notices of the system, which the user sees beside the windows.
//!
//! macOS shows them for an app bundle only, and asks the user once whether it
//! may. What it says about that goes to the application, so that the settings
//! can tell why there is no notice.

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSSet};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAction,
    UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use viareto_ui_model::{Key, Notice, Signal};

use super::{is_hidden, on_main, report, text, with};

const REFUSED: &str = "macOS does not show the notices of Viareto. You can allow them in System \
                       Settings, under Notifications.";

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`. The methods have the signatures of their protocol. The system
    // may call them on any thread, and they only hand something to the main
    // one.
    #[unsafe(super(NSObject))]
    #[thread_kind = AnyThread]
    pub struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl UNUserNotificationCenterDelegate for Listener {
        /// Without an answer there is no notice while the user is in a window
        /// of Viareto.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            answer: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            answer
                .call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let notice = response.notification().request().identifier();
            let action = response.actionIdentifier();
            // SAFETY: a constant of the system.
            let is_whole = *action == *unsafe { UNNotificationDefaultActionIdentifier };
            pressed(
                Key::new(notice.to_string()),
                (!is_whole).then(|| Key::new(action.to_string())),
            );
            done.call(());
        }
    }
);

fn pressed(notice: Key, button: Option<Key>) {
    on_main(move |_| {
        #[cfg(feature = "probe")]
        with(|state| state.notices.retain(|shown| shown.key != notice));
        report(Signal::Noticed { notice, button });
    });
}

/// The center of the system. It ends a program without a bundle.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    let has_bundle = NSBundle::mainBundle().bundleIdentifier().is_some();
    (has_bundle && !is_hidden()).then(UNUserNotificationCenter::currentNotificationCenter)
}

/// Listens to what the user does with a notice, also with one from before the
/// start.
pub fn listen(_: MainThreadMarker) {
    let Some(center) = center() else { return };
    // SAFETY: the initializer of NSObject has no conditions.
    let listener: Retained<Listener> = unsafe { msg_send![Listener::alloc(), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    // The center does not keep it alive.
    with(|state| state.listener = Some(listener));
}

/// Asks the user the first time, and later says what the answer was.
fn ask_and(then: impl Fn(&UNUserNotificationCenter) + Send + 'static) {
    let Some(center) = center() else {
        if !is_hidden() {
            report(Signal::Notices(Err(
                "macOS shows notices of an app bundle only. This program runs without one."
                    .to_owned(),
            )));
        }
        return;
    };
    let answered = RcBlock::new(move |may: Bool, error: *mut NSError| {
        let result = if may.as_bool() {
            Ok(())
        } else {
            // SAFETY: the system passes null or an error that lives for the
            // call.
            let error = unsafe { error.as_ref() };
            if let Some(error) = error {
                eprintln!("viareto: no notices: {error}");
            }
            Err(REFUSED.to_owned())
        };
        if result.is_ok() {
            then(&UNUserNotificationCenter::currentNotificationCenter());
        }
        on_main(move |_| report(Signal::Notices(result)));
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert,
        &answered,
    );
}

pub fn ask(_: MainThreadMarker) {
    ask_and(|_| {});
}

/// The buttons belong to a category, and the center wants all categories at
/// once. The name of one is the key of its notice.
fn category(notice: &Notice) -> Retained<UNNotificationCategory> {
    let actions = notice.buttons.iter().map(|button| {
        // The application comes to the front when it opens a window.
        UNNotificationAction::actionWithIdentifier_title_options(
            &text(button.key.as_str()),
            &text(&button.label),
            UNNotificationActionOptions::empty(),
        )
    });
    let actions: Vec<_> = actions.collect();
    UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
        &text(notice.key.as_str()),
        &NSArray::from_retained_slice(&actions),
        &NSArray::new(),
        UNNotificationCategoryOptions::empty(),
    )
}

pub fn show(notice: Notice, _: MainThreadMarker) {
    let all = with(|state| {
        state.notices.retain(|shown| shown.key != notice.key);
        state.notices.push(notice.clone());
        state.notices.clone()
    });
    ask_and(move |center| {
        let categories: Vec<_> = all.iter().map(category).collect();
        center.setNotificationCategories(&NSSet::from_retained_slice(&categories));
        let content = UNMutableNotificationContent::new();
        content.setTitle(&text(&notice.title));
        content.setBody(&text(&notice.text));
        content.setCategoryIdentifier(&text(notice.key.as_str()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &text(notice.key.as_str()),
            &content,
            None,
        );
        let added = RcBlock::new(|error: *mut NSError| {
            // SAFETY: as above.
            if let Some(error) = unsafe { error.as_ref() } {
                eprintln!("viareto: a notice was not shown: {error}");
            }
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
    });
}

pub fn withdraw(notice: &Key, _: MainThreadMarker) {
    with(|state| state.notices.retain(|shown| shown.key != *notice));
    if let Some(center) = center() {
        let names = NSArray::from_retained_slice(&[text(notice.as_str())]);
        center.removeDeliveredNotificationsWithIdentifiers(&names);
    }
}

/// Does what a press on the notice, or on a button of it, does.
#[cfg(feature = "probe")]
pub fn press(notice: &str, button: Option<&str>) -> bool {
    let is_there = with(|state| {
        let mut shown = state.notices.iter();
        shown.any(|shown| {
            let mut buttons = shown.buttons.iter();
            shown.key.as_str() == notice
                && button.is_none_or(|key| buttons.any(|button| button.key.as_str() == key))
        })
    });
    if is_there {
        pressed(notice.into(), button.map(Key::from));
    }
    is_there
}
