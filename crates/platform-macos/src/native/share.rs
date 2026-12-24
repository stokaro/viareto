//! The class that macOS makes for each use of the share menu.
//!
//! The app that shares gets the view of this class in a sheet, and learns of a
//! failure when there is none. The view is empty, and the request ends before
//! the sheet appears.
//!
//! # Safety
//!
//! - An app hands over its items on threads of its own. What the threads share
//!   is behind a [`Mutex`], and the object of the request may be used on any
//!   thread.
//! - The blocks are kept by those who call them.

use std::ffi::{CString, c_char, c_int};
use std::os::unix::ffi::OsStringExt as _;
use std::sync::{Arc, Mutex, PoisonError};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{ClassType as _, MainThreadOnly, Message as _, define_class, msg_send};
use objc2_app_kit::{
    NSRunningApplication, NSView, NSViewController, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_foundation::{
    NSArray, NSBundle, NSCocoaErrorDomain, NSData, NSError, NSExtensionContext, NSExtensionItem,
    NSExtensionRequestHandling, NSItemProvider, NSSecureCoding, NSString, NSURL,
    NSUserCancelledError, ns_string,
};

unsafe extern "C" {
    /// `<Foundation/NSExtension.h>` of the system. It is what the compiler
    /// makes the entry point of an extension.
    fn NSExtensionMain(count: c_int, arguments: *const *const c_char) -> c_int;
}

define_class!(
    // SAFETY: a subclass may bring its view in `loadView`, and the class has
    // no `Drop`. The methods have the signatures of the system.
    #[unsafe(super(NSViewController))]
    #[thread_kind = MainThreadOnly]
    #[name = "ViaretoShare"]
    struct Share;

    impl Share {
        #[unsafe(method(loadView))]
        fn load_view(&self) {
            self.setView(&NSView::new(self.mtm()));
        }
    }

    unsafe impl NSObjectProtocol for Share {}

    unsafe impl NSExtensionRequestHandling for Share {
        #[unsafe(method(beginRequestWithExtensionContext:))]
        fn begin(&self, context: &NSExtensionContext) {
            // SAFETY: the method of the superclass has the same signature.
            unsafe { msg_send![super(self), beginRequestWithExtensionContext: context] }
            gather(context);
        }
    }
);

pub fn run() -> c_int {
    // macOS looks the class up by its name, and it exists from here on.
    let _ = Share::class();
    let arguments: Vec<CString> = std::env::args_os()
        .filter_map(|argument| CString::new(argument.into_vec()).ok())
        .collect();
    let mut pointers: Vec<*const c_char> = arguments.iter().map(|text| text.as_ptr()).collect();
    let count = c_int::try_from(pointers.len()).unwrap_or_default();
    pointers.push(std::ptr::null());
    // SAFETY: the texts and the list with a null at its end live until the
    // function returns.
    unsafe { NSExtensionMain(count, pointers.as_ptr()) }
}

/// The links of one request, each in the place of its item.
struct Request {
    links: Vec<Option<String>>,
    /// How many items have not answered yet.
    missing: usize,
}

fn gather(context: &NSExtensionContext) {
    let link = ns_string!("public.url");
    let providers: Vec<Retained<NSItemProvider>> = context
        .inputItems()
        .iter()
        .filter_map(|item| item.downcast::<NSExtensionItem>().ok())
        .filter_map(|item| item.attachments())
        .flat_map(|attachments| attachments.to_vec())
        .filter(|provider| provider.hasItemConformingToTypeIdentifier(link))
        .collect();
    if providers.is_empty() {
        return hand_over(context, &[]);
    }
    let request = Arc::new(Mutex::new(Request {
        links: vec![None; providers.len()],
        missing: providers.len(),
    }));
    for (place, provider) in providers.into_iter().enumerate() {
        let (request, context) = (Arc::clone(&request), context.retain());
        let answer = RcBlock::new(
            move |item: *mut ProtocolObject<dyn NSSecureCoding>, _: *mut NSError| {
                // SAFETY: the system passes an object or null.
                let link = unsafe { item.as_ref() }.and_then(text);
                let mut request = request.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(slot) = request.links.get_mut(place) {
                    *slot = link;
                }
                request.missing = request.missing.saturating_sub(1);
                if request.missing == 0 {
                    let links: Vec<String> = request.links.drain(..).flatten().collect();
                    drop(request);
                    hand_over(&context, &links);
                }
            },
        );
        // SAFETY: there are no options, and the block has the type that the
        // function wants. The provider copies it.
        unsafe {
            provider.loadItemForTypeIdentifier_options_completionHandler(
                link,
                None,
                RcBlock::as_ptr(&answer),
            );
        }
    }
}

/// An app can hand over the link itself, its bytes or its text.
fn text(item: &ProtocolObject<dyn NSSecureCoding>) -> Option<String> {
    // SAFETY: every object of the system that can be coded is an NSObject.
    let item: &NSObject = unsafe { &*std::ptr::from_ref(item).cast() };
    if let Some(url) = item.downcast_ref::<NSURL>() {
        return Some(url.absoluteString()?.to_string());
    }
    if let Some(data) = item.downcast_ref::<NSData>() {
        return String::from_utf8(data.to_vec()).ok();
    }
    let text = item.downcast_ref::<NSString>()?;
    Some(text.to_string())
}

/// The application that the extension is a part of.
fn application() -> Option<Retained<NSURL>> {
    let own = NSBundle::mainBundle().bundleURL();
    // Viareto.app/Contents/PlugIns/ViaretoShare.appex
    own.URLByDeletingLastPathComponent()?
        .URLByDeletingLastPathComponent()?
        .URLByDeletingLastPathComponent()
}

fn hand_over(context: &NSExtensionContext, links: &[String]) {
    let command = NSString::from_str(&crate::share::command(links));
    let (Some(command), Some(application)) = (NSURL::URLWithString(&command), application()) else {
        return give_up(context, None);
    };
    if links.is_empty() {
        return give_up(context, None);
    }
    let context = context.retain();
    let done = RcBlock::new(move |_: *mut NSRunningApplication, error: *mut NSError| {
        // SAFETY: the system passes an error or null.
        match unsafe { error.as_ref() } {
            Some(error) => give_up(&context, Some(error)),
            // SAFETY: there are no items and no block.
            None => unsafe {
                context.completeRequestReturningItems_completionHandler(None, None);
            },
        }
    });
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
        &NSArray::from_slice(&[&*command]),
        &application,
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&done),
    );
}

/// The app that shares learns that the links went nowhere.
fn give_up(context: &NSExtensionContext, error: Option<&NSError>) {
    let nothing;
    let error = match error {
        Some(error) => error,
        None => {
            // SAFETY: the domain is a constant of the system, and there is no
            // dictionary.
            nothing = unsafe {
                NSError::errorWithDomain_code_userInfo(
                    NSCocoaErrorDomain,
                    NSUserCancelledError,
                    None,
                )
            };
            &nothing
        }
    };
    context.cancelRequestWithError(error);
}
