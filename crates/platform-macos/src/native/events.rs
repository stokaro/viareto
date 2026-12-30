//! What the system tells the application: links, files, pages from another
//! device, the services for a selection, a second start, the end. And the
//! question for the default browser.

use std::cell::RefCell;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationDelegate,
    NSApplicationTerminateReply, NSMenu, NSMenuDelegate, NSMenuItem, NSPasteboard,
    NSRunningApplication, NSUserActivityRestoring, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSBundle, NSError, NSNotification,
    NSObjectProtocol, NSString, NSURL, NSUnderlyingErrorKey, NSUserActivity,
    NSUserActivityTypeBrowsingWeb,
};
use viareto_ui_model::{Arrived, Origin, Selected, Sender, ShellProblem, Signal, Surface};

use super::{menu, on_main, report, selection, terminal, text, with};

/// Four letters as the number that Apple events use.
const fn code(letters: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*letters)
}

const GET_URL: u32 = code(b"GURL");
const DIRECT_OBJECT: u32 = code(b"----");
const SENDER_PROCESS: u32 = code(b"spid");

/// More steps than any real way from an app to its helper has.
const STEPS: usize = 16;

/// A link brings Viareto to the front shortly before it arrives. After a
/// longer time there, the user is in a window of Viareto.
const COMING: Duration = Duration::from_secs(2);

/// The program that hands over what comes through AirDrop, and the app for
/// its messages.
const SHARING: [&str; 2] = [
    "/usr/libexec/sharingd",
    "/System/Library/CoreServices/AirDropUI.app",
];

/// The app that the user worked in last.
#[derive(Default)]
pub struct Front {
    other: Option<Retained<NSRunningApplication>>,
    /// Since when Viareto itself is in front.
    own: Option<Instant>,
    /// When a link came that the user does not wait for.
    unasked: Option<Instant>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`. The methods have the signatures of their protocols. The one for
    // Apple events has the signature that NSAppleEventManager documents, and
    // those for the services the one from the guide for services.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Front>]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        /// Before this, the event with the link that started the program has
        /// not been handled yet, so it is not too late.
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will_finish_launching(&self, _: &NSNotification) {
            let manager = NSAppleEventManager::sharedAppleEventManager();
            // SAFETY: the delegate lives as long as the program and has the
            // method.
            unsafe {
                manager.setEventHandler_andSelector_forEventClass_andEventID(
                    self,
                    sel!(openLink:reply:),
                    GET_URL,
                    GET_URL,
                );
            }
            let workspace = NSWorkspace::sharedWorkspace();
            if let Some(app) = workspace.frontmostApplication() {
                self.comes_forward(app);
            }
            // SAFETY: the delegate lives as long as the program and has the
            // method. The name is a constant of the system.
            unsafe {
                workspace.notificationCenter().addObserver_selector_name_object(
                    self,
                    sel!(appActivated:),
                    Some(NSWorkspaceDidActivateApplicationNotification),
                    None,
                );
            }
        }

        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            // SAFETY: the delegate lives as long as the program and has the
            // methods that the property list names.
            unsafe {
                NSApplication::sharedApplication(self.mtm()).setServicesProvider(Some(self));
            }
            report(Signal::Started);
        }

        /// Files, and links from a caller that does not send the event above.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
            let mut arrived = event.map(|event| self.arrived(&event)).unwrap_or_default();
            for url in urls {
                let path = url.isFileURL().then(|| url.path()).flatten();
                if let Some(path) = path {
                    arrived.files.push(PathBuf::from(path.to_string()));
                } else if let Some(link) = url.absoluteString() {
                    arrived.links.push(link.to_string());
                }
            }
            report(Signal::Arrived(arrived));
        }

        /// A page that the user had open on another device.
        #[unsafe(method(application:continueUserActivity:restorationHandler:))]
        fn continue_activity(
            &self,
            _: &NSApplication,
            activity: &NSUserActivity,
            _: &DynBlock<dyn Fn(NonNull<NSArray<ProtocolObject<dyn NSUserActivityRestoring>>>)>,
        ) -> bool {
            // SAFETY: the name is a constant of the system.
            let is_page = *activity.activityType() == *unsafe { NSUserActivityTypeBrowsingWeb };
            let page = activity.webpageURL().filter(|_| is_page);
            let page = page.and_then(|page| page.absoluteString());
            let is_taken = page.is_some();
            if let Some(page) = page {
                report(Signal::Arrived(Arrived {
                    links: vec![page.to_string()],
                    sender: Sender::OtherDevice,
                    origin: Origin::Handoff,
                    clicked: true,
                    ..Arrived::default()
                }));
            }
            is_taken
        }

        #[unsafe(method(application:didFailToContinueUserActivityWithType:error:))]
        fn activity_failed(&self, _: &NSApplication, _: &NSString, error: &NSError) {
            report(Signal::Failed(ShellProblem::Handoff(error.localizedDescription().to_string())));
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_reopen(&self, _: &NSApplication, _: bool) -> bool {
            report(Signal::Reopened);
            false
        }

        /// The user or the system ends the program. Links that are on their
        /// way open first.
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            let may_quit = with(|state| {
                state.asked_to_quit = !state.may_quit;
                state.may_quit
            });
            if may_quit {
                return NSApplicationTerminateReply::TerminateNow;
            }
            report(Signal::Ending);
            NSApplicationTerminateReply::TerminateLater
        }
    }

    unsafe impl NSMenuDelegate for Delegate {
        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, _: &NSMenu) {
            menu::opened(self.mtm());
            report(Signal::Opening(Surface::TrayMenu));
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _: &NSMenu) {
            menu::closed(self.mtm());
        }
    }

    impl Delegate {
        #[unsafe(method(openLink:reply:))]
        fn open_link(&self, event: &NSAppleEventDescriptor, _: &NSAppleEventDescriptor) {
            let links = event
                .paramDescriptorForKeyword(DIRECT_OBJECT)
                .map(|links| strings(&links))
                .unwrap_or_default();
            report(Signal::Arrived(Arrived {
                links,
                ..self.arrived(event)
            }));
        }

        #[unsafe(method(openLinks:userData:error:))]
        fn open_links(&self, selected: &NSPasteboard, _: Option<&NSString>, _: *mut *mut NSString) {
            self.selected(selected, false);
        }

        #[unsafe(method(chooseForLinks:userData:error:))]
        fn choose_for_links(
            &self,
            selected: &NSPasteboard,
            _: Option<&NSString>,
            _: *mut *mut NSString,
        ) {
            self.selected(selected, true);
        }

        #[unsafe(method(appActivated:))]
        fn app_activated(&self, notification: &NSNotification) {
            // SAFETY: the system documents the app as the value for this key.
            let app = notification
                .userInfo()
                .and_then(|info| info.objectForKey(unsafe { NSWorkspaceApplicationKey }))
                .and_then(|app| app.downcast::<NSRunningApplication>().ok());
            if let Some(app) = app {
                self.comes_forward(app);
            }
        }

        #[unsafe(method(chooseEntry:))]
        fn choose_entry(&self, item: &NSMenuItem) {
            menu::chosen(item);
        }
    }
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Delegate> {
        let this = Delegate::alloc(mtm).set_ivars(RefCell::default());
        // SAFETY: `init` is the designated initializer of NSObject.
        let this: Retained<Delegate> = unsafe { msg_send![super(this), init] };
        this
    }

    fn comes_forward(&self, app: Retained<NSRunningApplication>) {
        let mut front = self.ivars().borrow_mut();
        if app == NSRunningApplication::currentApplication() {
            front.own.get_or_insert_with(Instant::now);
            let is_for_link = front.unasked.is_some_and(|since| since.elapsed() < COMING);
            drop(front);
            if is_for_link {
                self.give_back();
            }
        } else {
            let id = app.bundleIdentifier();
            *front = Front {
                other: Some(app),
                ..Front::default()
            };
            drop(front);
            menu::dismiss();
            if let Some(id) = id {
                report(Signal::CameForward(id.to_string()));
            }
        }
    }

    /// The system brings Viareto to the front for every link, and the keyboard
    /// comes with it. The user of another app goes on typing there, so that app
    /// gets it back, unless a window of Viareto had it already.
    fn give_back(&self) {
        let app = NSApplication::sharedApplication(self.mtm());
        if !app.isActive() || app.keyWindow().is_some() {
            return;
        }
        let other = self.ivars().borrow().other.clone();
        if let Some(other) = other {
            other.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }

    /// Who sent an event, and how the links came to him.
    fn arrived(&self, event: &NSAppleEventDescriptor) -> Arrived {
        let process = sending_process(event);
        let source = process.and_then(program);
        let is_shared = source.as_ref().is_some_and(|path| {
            path.ancestors()
                .any(|folder| folder.ends_with(crate::share::BUNDLE))
        });
        // Only a share extension has a sheet that hands the keyboard back
        // to its host after handing the link to us.
        let front = self.ivars().borrow();
        let host = front.other.as_ref().filter(|_| is_shared);
        super::picker::sharing_from(host.map(|app| app.processIdentifier()));
        drop(front);
        if source.is_some_and(|path| shares(&path)) {
            return Arrived {
                sender: Sender::AirDrop,
                origin: Origin::Airdrop,
                clicked: true,
                ..Arrived::default()
            };
        }
        // The extension for the share menu does not learn in which app the
        // user is.
        let clicked = is_shared || process.is_some_and(|process| self.is_awaited(process));
        let sender = if is_shared {
            self.in_front()
        } else {
            self.sender(process)
        };
        if !clicked {
            self.ivars().borrow_mut().unasked = Some(Instant::now());
            self.give_back();
        }
        Arrived {
            sender,
            clicked,
            ..Arrived::default()
        }
    }

    /// Whether the user waits for what this process opens. It is the app in
    /// front then, a helper from its bundle, a command that this app runs
    /// itself, or one that they typed in a terminal. A command that another
    /// program runs is none of these, even when that program runs in the
    /// terminal in front.
    fn is_awaited(&self, process: i32) -> bool {
        let front = self.ivars().borrow();
        let is_coming = front.own.is_none_or(|since| since.elapsed() < COMING);
        let Some(front) = front.other.as_ref().filter(|_| is_coming) else {
            return false;
        };
        let app = front.processIdentifier();
        if app == process || terminal::parent(process) == Some(app) {
            return true;
        }
        let bundle = front.bundleURL().and_then(|url| url.path());
        let is_inside = |bundle: &str| program(process).is_some_and(|it| it.starts_with(bundle));
        if bundle.is_some_and(|bundle| is_inside(&bundle.to_string())) {
            return true;
        }
        terminal::is_typed(process, app)
    }

    /// The user has chosen a service of Viareto in another app.
    fn selected(&self, selected: &NSPasteboard, ask: bool) {
        report(Signal::Selected(Selected {
            pieces: selection::pieces(selected),
            ask,
            sender: self.in_front(),
        }));
    }

    /// The app of the process that sent a link. Some apps leave it to the command `open`,
    /// which often has ended when the event comes. Its parent says who it was
    /// while it is there, and after that the app in front is a guess.
    fn sender(&self, mut process: Option<i32>) -> Sender {
        for _ in 0..STEPS {
            // The first process of the system started all others.
            let Some(id) = process.filter(|id| *id > 1) else {
                break;
            };
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(id);
            if let Some(sender) = app.and_then(|app| named(&app, true)) {
                return sender;
            }
            process = parent(id);
        }
        self.in_front()
    }

    /// The app in front, which is a guess.
    fn in_front(&self) -> Sender {
        let front = self.ivars().borrow();
        let is_coming = front.own.is_none_or(|since| since.elapsed() < COMING);
        let other = front.other.as_ref().filter(|_| is_coming);
        other
            .and_then(|app| named(app, false))
            .unwrap_or(Sender::Program)
    }

    pub fn as_menu_delegate(&self) -> &ProtocolObject<dyn NSMenuDelegate> {
        ProtocolObject::from_ref(self)
    }
}

fn sending_process(event: &NSAppleEventDescriptor) -> Option<i32> {
    let process = event.attributeDescriptorForKeyword(SENDER_PROCESS)?;
    Some(process.int32Value())
}

fn shares(program: &Path) -> bool {
    SHARING.iter().any(|sharing| program.starts_with(sharing))
}

/// The file of a program that runs.
fn program(process: i32) -> Option<PathBuf> {
    let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let size = u32::try_from(path.len()).ok()?;
    // SAFETY: the buffer is ours and has the size that the call gets.
    let length = unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), size) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(
        path.get(..length)?,
    )))
}

/// One text, or the texts of a list.
fn strings(descriptor: &NSAppleEventDescriptor) -> Vec<String> {
    let count = descriptor.numberOfItems();
    if count > 0 {
        return (1..=count)
            .filter_map(|index| descriptor.descriptorAtIndex(index)?.stringValue())
            .map(|link| link.to_string())
            .collect();
    }
    descriptor
        .stringValue()
        .map(|link| link.to_string())
        .into_iter()
        .collect()
}

/// `None` for a program without a bundle, such as a command in a terminal.
fn named(app: &NSRunningApplication, is_certain: bool) -> Option<Sender> {
    let id = app.bundleIdentifier()?.to_string();
    let name = app.localizedName();
    Some(Sender::App {
        name: name.map_or_else(|| id.clone(), |name| name.to_string()),
        id,
        is_certain,
    })
}

/// The process that started this one, as long as this one runs.
fn parent(process: i32) -> Option<i32> {
    let mut about = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = i32::try_from(size_of::<libc::proc_bsdinfo>()).ok()?;
    let to = about.as_mut_ptr().cast();
    // SAFETY: the structure is ours and has the size that the call gets.
    let filled =
        unsafe { libc::proc_pidinfo(process, libc::PROC_PIDTBSDINFO, 0, to, size) } == size;
    // SAFETY: the call says that it filled the whole structure.
    let about = filled.then(|| unsafe { about.assume_init() })?;
    i32::try_from(about.pbi_ppid).ok()
}

/// Asks for http first and for https after the user agreed. A refusal would
/// bring the question a second time otherwise.
pub fn claim_links(_: MainThreadMarker) {
    let bundle = NSBundle::mainBundle();
    if bundle.bundleIdentifier().is_none() {
        report(Signal::Claimed(Err(ShellProblem::DefaultNeedsBundle)));
        return;
    }
    if let Some(path) = bundle.bundleURL().path() {
        ask_for_both(PathBuf::from(path.to_string()));
    }
}

/// Asks the same for another app.
pub fn give_links_to(app: &Path, _: MainThreadMarker) {
    ask_for_both(app.to_owned());
}

fn ask_for_both(app: PathBuf) {
    ask_for(&app.clone(), "http", move || {
        let app = app.clone();
        on_main(move |_| {
            ask_for(&app, "https", || {
                on_main(|_| report(Signal::Claimed(Ok(()))));
            });
        });
    });
}

/// What an error of the system means. The user's refusal comes as an error
/// about a file, and only the error under it tells the two apart.
fn answer(error: &NSError) -> Result<(), String> {
    const REFUSED: isize = -128;
    let words = error.localizedDescription();
    // SAFETY: the system documents an error as the value for this key.
    let cause = error
        .userInfo()
        .objectForKey(unsafe { NSUnderlyingErrorKey })
        .and_then(|cause| cause.downcast::<NSError>().ok());
    match cause {
        Some(cause) if cause.code() == REFUSED => Ok(()),
        Some(cause) => Err(format!("{words} ({} {})", cause.domain(), cause.code())),
        None => Err(words.to_string()),
    }
}

fn ask_for(app: &Path, scheme: &str, then: impl Fn() + 'static) {
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes null or an error that lives for the call.
        match unsafe { error.as_ref() } {
            None => then(),
            Some(error) => {
                let answer = answer(error).map_err(ShellProblem::System);
                on_main(move |_| report(Signal::Claimed(answer)));
            }
        }
    });
    let scheme: Retained<NSString> = text(scheme);
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &NSURL::fileURLWithPath(&text(&app.to_string_lossy())),
            &scheme,
            Some(&done),
        );
}

#[cfg(test)]
mod tests {
    use objc2::runtime::AnyObject;
    use objc2_foundation::NSDictionary;

    use super::*;

    /// The errors that macOS 15.8 and 26.7 return.
    #[test]
    fn a_refusal_is_no_error() {
        let file = |under: isize| {
            let domain = NSString::from_str("NSOSStatusErrorDomain");
            let cause = NSError::new(under, &domain);
            // SAFETY: the key is a constant, and its value is an error.
            let info = NSDictionary::<NSString, AnyObject>::from_slices(
                &[unsafe { NSUnderlyingErrorKey }],
                &[&cause],
            );
            // SAFETY: the dictionary has the types that the key asks for.
            unsafe {
                NSError::errorWithDomain_code_userInfo(
                    &NSString::from_str("NSCocoaErrorDomain"),
                    256,
                    Some(&info),
                )
            }
        };
        assert_eq!(answer(&file(-128)), Ok(()));
        let failed = answer(&file(-54)).unwrap_err();
        assert!(failed.ends_with("(NSOSStatusErrorDomain -54)"), "{failed}");
    }

    #[test]
    fn a_link_from_airdrop_comes_from_the_sharing_service() {
        for path in [
            "/usr/libexec/sharingd",
            "/System/Library/CoreServices/AirDropUI.app/Contents/MacOS/AirDropUI",
        ] {
            assert!(shares(Path::new(path)), "{path}");
        }
        for path in ["/usr/libexec/sharingd2", "/Applications/sharingd", "/"] {
            assert!(!shares(Path::new(path)), "{path}");
        }
        let own = i32::try_from(std::process::id()).unwrap();
        assert_eq!(program(own), std::env::current_exe().ok());
        assert_eq!(program(-1), None);
    }
}
