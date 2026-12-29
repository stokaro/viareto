//! Offline experiment for #47. A store answers asynchronously, often after
//! the user has left the purchase screen. A click has no reason to wait.
#![cfg(test)]
#![forbid(unsafe_code)]

use std::time::UNIX_EPOCH;
use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::ports::Utc;
use viareto_core::ports::fake::FakeSystem;
use viareto_core::request::{Channel, Request};
use viareto_core::route::Router;
use viareto_core::rules::{Matcher, MatcherKind, Rule, Rules};
use viareto_core::settings::{self, Settings};
use viareto_core::target::Target;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Operation {
    Read,
    Buy,
    Restore,
}

// A local observer generation. No account identifier leaves the store.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Session(usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RequestId {
    session: Session,
    serial: usize,
    operation: Operation,
}

// The OS adapter would verify the product and signed evidence before
// reporting a definitive result. A failed read is not a revocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Evidence {
    Owned,
    Absent,
    Revoked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResultFromStore {
    Verified(Evidence),
    Pending,
    Canceled,
    Unverified,
    Failed,
}

#[derive(Default)]
struct Access {
    session: Session,
    trial: edition::trial::Trial,
    serial: usize,
    outstanding: Option<RequestId>,
    last: Option<Evidence>,
    pending: bool,
}

impl Access {
    fn unlocked(&self) -> bool {
        self.last == Some(Evidence::Owned)
    }

    // A confirmed change of account invalidates the old listener as well
    // as all of its requests. A failed store read must never trigger this.
    fn switch_account(&mut self) {
        *self = Self {
            session: Session(self.session.0 + 1),
            ..Self::default()
        };
    }

    // Only the two explicit user actions can request store UI. A read
    // begun at launch may finish after a purchase or an outside change.
    fn request(&mut self, operation: Operation) -> Option<RequestId> {
        if self
            .outstanding
            .is_some_and(|id| id.operation != Operation::Read)
            || (operation == Operation::Buy && (self.pending || self.unlocked()))
        {
            return None;
        }
        self.serial += 1;
        let id = RequestId {
            session: self.session,
            serial: self.serial,
            operation,
        };
        self.outstanding = Some(id);
        Some(id)
    }

    // A definitive update from the store supersedes any older request.
    fn changed(&mut self, session: Session, value: Evidence) {
        if self.session != session {
            return;
        }
        self.last = Some(value);
        self.outstanding = None;
        self.pending = false;
    }

    fn complete(&mut self, id: RequestId, result: ResultFromStore) {
        if self.outstanding != Some(id) {
            return;
        }
        self.outstanding = None;
        match result {
            // A lookup can still show no entitlement while another
            // device is waiting for someone to approve this purchase.
            ResultFromStore::Verified(Absent) if self.pending => {}
            ResultFromStore::Verified(value) => self.changed(id.session, value),
            ResultFromStore::Pending if id.operation == Operation::Buy => self.pending = true,
            _ => {}
        }
    }
}

// Exercise the exact selection code used by the desktop preview. No
// platform toolkit or purchase client is needed by this standalone test.
mod choices;
#[path = "../../../apps/viareto/src/edition.rs"]
mod edition;
mod trials;

/// A real router with fake browsers. No account data or network requests.
struct Desktop {
    platform: Platform,
    access: Access,
    settings: Settings,
}

impl Desktop {
    fn start(platform: Platform) -> Self {
        let mut rule = Rule::new("one", "Test", Target::browser("chrome"));
        rule.matchers
            .push(Matcher::new(MatcherKind::Domain, &["team.example"]));
        Self {
            platform,
            access: Access::default(),
            settings: Settings {
                primary: Some(Target::browser("firefox")),
                rules: vec![rule],
                ..Settings::default()
            },
        }
    }

    fn click(&self) {
        let browsers = FakeSystem::with_browsers();
        let mut expected = Vec::new();
        let team = if !self.edition().limited() {
            "Chrome"
        } else {
            "Firefox"
        };
        for (domain, name) in [("team", team), ("other", "Firefox")] {
            let at = format!("https://{domain}.example/link");
            let click = Request::new(Channel::Click, vec![Link::parse(&at).unwrap()]);
            let report = self.deliver(&browsers, click);
            assert_eq!(report.opened.len(), 1);
            assert!(report.lost.is_empty() && report.question.is_none());
            expected.push((name.to_owned(), vec![at]));
            assert_eq!(browsers.opened(), expected);
        }
    }
}

use Evidence::{Absent, Owned, Revoked};
use Operation::{Buy, Read, Restore};
use ResultFromStore::{Canceled, Failed, Pending, Unverified, Verified};

const DESKTOPS: [Platform; 2] = [Platform::Macos, Platform::Windows];

/// A fake store retains the last verified result outside application settings.
/// A test can delay its response or deliver an outside change first.
#[derive(Default)]
struct Store {
    trial_start: Option<std::time::SystemTime>,
    cached: Option<Evidence>,
    // One simulated account. This marker never grants access.
    waiting_for_approval: bool,
    prompts: Vec<Operation>,
}

impl Store {
    fn request(&mut self, app: &mut Desktop, operation: Operation) -> RequestId {
        let id = app.access.request(operation).unwrap();
        if operation != Read {
            self.prompts.push(operation);
        }
        id
    }

    fn resolve(&mut self, app: &mut Desktop, id: RequestId, result: ResultFromStore) {
        if app.access.outstanding != Some(id) {
            return;
        }
        app.access.complete(id, result);
        self.waiting_for_approval = app.access.pending;
        if let Verified(value) = result
            && !app.access.pending
        {
            self.cached = Some(value);
        }
    }

    fn reopen(&self, platform: Platform) -> Desktop {
        let mut app = Desktop::start(platform);
        app.access.pending = self.waiting_for_approval;
        app
    }

    fn read_cache(&mut self, app: &mut Desktop) {
        let read = self.request(app, Read);
        app.click();
        self.resolve(app, read, self.cached.map_or(Failed, Verified));
    }

    fn update(&mut self, app: &mut Desktop, evidence: Evidence) {
        self.cached = Some(evidence);
        self.waiting_for_approval = false;
        app.access.changed(app.access.session, evidence);
    }
}

#[test]
fn no_answer_is_needed_for_a_click() {
    for platform in DESKTOPS {
        for operation in [Read, Buy, Restore] {
            for result in [Canceled, Failed, Unverified, Verified(Absent)] {
                let mut app = Desktop::start(platform);
                let mut store = Store::default();
                let id = store.request(&mut app, operation);
                let before = store.prompts.clone();
                app.click();
                assert_eq!(store.prompts, before);
                assert_eq!(app.access.outstanding, Some(id));
                app.access.complete(id, result);
                assert!(!app.access.unlocked());
                assert_eq!(app.access.outstanding, None);
                app.click();
            }
        }
    }
}

#[test]
fn approval_and_revocation_take_effect_during_a_session() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        let original = settings::export(&app.settings, Some(platform));
        let id = store.request(&mut app, Buy);
        assert!(app.access.request(Buy).is_none());
        assert!(app.access.request(Restore).is_none());
        app.access.complete(id, Pending);
        assert!(!app.access.unlocked());
        assert!(app.access.pending);
        app.click();
        // An ordinary lookup while waiting cannot settle a pending purchase.
        store.cached = Some(Absent);
        store.read_cache(&mut app);
        assert!(app.access.request(Buy).is_none());
        store.update(&mut app, Owned);
        assert!(app.access.unlocked());
        assert!(!app.access.pending);
        assert!(app.access.request(Buy).is_none());
        app.click();
        store.update(&mut app, Revoked);
        assert!(!app.access.unlocked());
        app.click();
        assert_eq!(store.prompts, [Buy]);
        assert_eq!(settings::export(&app.settings, Some(platform)), original);
    }
}

#[test]
fn restart_and_restore_need_a_store_result_even_with_the_same_settings() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        store.read_cache(&mut app);
        assert!(!app.access.unlocked());
        assert!(store.prompts.is_empty());

        let purchase = store.request(&mut app, Buy);
        store.cached = Some(Owned);
        app.access.complete(purchase, Verified(Owned));
        assert!(app.access.unlocked());
        app.click();
        let saved = settings::write(&app.settings);
        let exported = settings::export(&app.settings, Some(platform));
        app.settings = Settings::default();
        assert!(app.access.unlocked());

        let mut offline = Desktop::start(platform);
        offline.settings = settings::read(&saved).settings;
        assert!(!offline.access.unlocked());
        store.read_cache(&mut offline);
        assert!(offline.access.unlocked());
        assert_eq!(store.prompts, [Buy]);
        for error in [Canceled, Unverified, Failed] {
            let restore = store.request(&mut offline, Restore);
            offline.access.complete(restore, error);
            assert!(offline.access.unlocked());
            offline.click();
        }

        let mut other = Desktop::start(platform);
        other.settings = settings::read(&exported).settings;
        let mut fresh = Store::default();
        fresh.read_cache(&mut other);
        assert!(!other.access.unlocked());
        let restore = fresh.request(&mut other, Restore);
        other.click();
        other.access.complete(restore, Verified(Owned));
        assert!(other.access.unlocked());
        assert_eq!(fresh.prompts, [Restore]);
        other.click();
        assert_eq!(settings::write(&other.settings), saved);
    }
}

#[test]
fn an_old_response_cannot_undo_a_newer_result() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        let slow = store.request(&mut app, Read);
        let buy = store.request(&mut app, Buy);
        app.access.complete(slow, Verified(Absent));
        assert_eq!(app.access.outstanding, Some(buy));
        app.access.complete(buy, Verified(Owned));
        app.access.complete(slow, Verified(Absent));
        assert!(app.access.unlocked());
        app.click();

        let restore = store.request(&mut app, Restore);
        store.update(&mut app, Revoked);
        app.access.complete(restore, Verified(Owned));
        assert!(!app.access.unlocked());
        app.click();

        let read = store.request(&mut app, Read);
        store.update(&mut app, Owned);
        app.access.complete(read, Verified(Revoked));
        assert!(app.access.unlocked());
        app.click();
    }
}

#[test]
fn an_unsettled_purchase_cannot_be_requested_twice() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        let purchase = store.request(&mut app, Buy);
        assert!(app.access.request(Read).is_none());
        app.access.complete(purchase, Pending);

        for result in [Verified(Absent), Failed, Unverified, Canceled] {
            for operation in [Read, Restore] {
                let id = store.request(&mut app, operation);
                app.click();
                app.access.complete(id, result);
                assert!(app.access.pending);
                assert!(!app.access.unlocked());
                assert!(app.access.request(Buy).is_none());
            }
        }

        // An explicit denial settles the purchase. An empty lookup alone
        // cannot distinguish a denial from an approval still in progress.
        store.update(&mut app, Absent);
        assert!(!app.access.pending);
        assert!(!app.access.unlocked());
        let again = store.request(&mut app, Buy);
        app.access.complete(again, Verified(Owned));
        assert!(app.access.unlocked());
        app.click();
        assert_eq!(
            store.prompts,
            [Buy, Restore, Restore, Restore, Restore, Buy]
        );
    }
}

#[test]
fn old_store_callbacks_cannot_unlock_a_new_session() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let saved = settings::write(&app.settings);
        let mut previous = Store::default();
        let old_read = previous.request(&mut app, Read);
        previous.update(&mut app, Owned);
        assert!(app.access.unlocked());

        let old_listener = app.access.session;
        app.access.switch_account();
        assert!(!app.access.unlocked());
        let mut current = Store::default();
        let new_read = current.request(&mut app, Read);
        assert_eq!(old_read.serial, new_read.serial);
        app.access.complete(old_read, Verified(Owned));
        app.access.changed(old_listener, Owned);
        assert!(!app.access.unlocked());
        assert_eq!(app.access.outstanding, Some(new_read));
        app.click();
        app.access.complete(new_read, Verified(Absent));
        assert!(!app.access.unlocked());

        let buy = current.request(&mut app, Buy);
        app.access.complete(buy, Pending);
        app.access.changed(old_listener, Revoked);
        assert!(app.access.pending);
        current.update(&mut app, Owned);
        app.access.changed(old_listener, Revoked);
        assert!(app.access.unlocked());
        app.click();
        assert_eq!(settings::write(&app.settings), saved);
    }
}

#[test]
fn restarting_offline_cannot_offer_a_second_purchase_during_approval() {
    for platform in DESKTOPS {
        for cache in [None, Some(Absent)] {
            for decision in [Absent, Owned] {
                let mut store = Store::default();
                let mut first = Desktop::start(platform);
                let buy = store.request(&mut first, Buy);
                store.resolve(&mut first, buy, Pending);
                first.click();

                // The same account can have no cached entitlement, or a
                // cached negative response that predates the purchase.
                store.cached = cache;
                let mut other = Store::default().reopen(platform);
                assert!(other.access.request(Buy).is_some());
                let mut again = store.reopen(platform);
                assert!(!again.access.unlocked());
                assert!(again.access.request(Buy).is_none());
                again.click();
                store.read_cache(&mut again);
                assert!(!again.access.unlocked());
                assert!(again.access.request(Buy).is_none());
                again.click();

                assert!(store.reopen(platform).access.pending);

                // Only an explicit outcome settles the pending request.
                store.update(&mut again, decision);
                store.resolve(&mut again, buy, Pending);
                assert!(!again.access.pending);
                assert_eq!(again.access.unlocked(), decision == Owned);
                assert_eq!(again.access.request(Buy).is_some(), decision == Absent);
                again.click();

                let mut settled = store.reopen(platform);
                assert!(!settled.access.pending);
                assert!(!settled.access.unlocked());
                store.read_cache(&mut settled);
                assert_eq!(settled.access.unlocked(), decision == Owned);
                assert_eq!(settled.access.request(Buy).is_some(), decision == Absent);
                assert_eq!(store.prompts, [Buy]);
                settled.click();
            }
        }
    }
}
