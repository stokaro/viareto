//! A simulated store for one account. A verified start and the owned
//! product survive independently of the links and application settings.

use super::edition::Edition;
use super::edition::trial::{Event, LENGTH, Trial};
use super::*;
use std::time::{Duration, SystemTime};

impl Desktop {
    pub(super) fn edition(&self) -> Edition {
        let mut edition = Edition::preview(self.platform, true);
        if let Edition::Store { trial, .. } = &mut edition {
            *trial = self.access.trial;
        }
        edition.purchased(self.access.unlocked())
    }

    fn observe(&mut self, session: Session, event: Event, now: SystemTime) {
        // A late reply from another account carries no evidence for this
        // account. We still have to check the current clock after sleep.
        let event = if self.access.session == session {
            event
        } else {
            Event::Check
        };
        if let Edition::Store { trial, .. } = self.edition().step(event, now) {
            self.access.trial = trial;
        }
    }

    // Exercise both the access policy and the router for every transition.
    fn expect_access(&self, full: bool) {
        assert_eq!(!self.edition().limited(), full);
        self.click();
    }
}

impl Store {
    fn offline(&self, platform: Platform, now: SystemTime) -> Desktop {
        let mut desktop = self.reopen(platform);
        if let Some(start) = self.trial_start {
            desktop.observe(desktop.access.session, Event::Verified(start), now);
        }
        if let Some(cached) = self.cached {
            desktop.access.changed(desktop.access.session, cached);
        }
        desktop
    }
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn offline_restarts_use_the_old_date_and_no_setting_carries_access() {
    for platform in DESKTOPS {
        let start = UNIX_EPOCH + LENGTH;
        let store = Store {
            trial_start: Some(start),
            ..Store::default()
        };
        let end = start + Duration::from_secs(14 * 86_400);
        let mut owner = store.offline(platform, end - SECOND);
        owner.expect_access(true);
        assert_eq!(owner.edition().trial().deadline(), Some(end));
        let copy = owner.settings.clone();
        let exported = settings::export(&copy, Some(platform));
        let mut fresh = Store::default().offline(platform, start);
        fresh.settings = copy;
        fresh.expect_access(false);
        owner.settings = Settings::default();
        assert!(!owner.edition().limited());
        for at in [end, end + LENGTH] {
            let reopened = store.offline(platform, at);
            reopened.expect_access(false);
            assert_eq!(reopened.edition().trial(), Trial::Ended);
            assert_eq!(
                exported,
                settings::export(&reopened.settings, Some(platform))
            );
        }
        assert!(store.prompts.is_empty());
    }
}

#[test]
fn cancellation_and_obsolete_account_updates_never_grant_a_trial() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let old = app.access.session;
        for event in [
            Event::Offer("$1.00"),
            Event::Request,
            Event::Canceled,
            Event::Request,
        ] {
            app.observe(old, event, UNIX_EPOCH);
            app.expect_access(false);
        }
        app.access.switch_account();
        app.observe(old, Event::Verified(UNIX_EPOCH), UNIX_EPOCH);
        app.expect_access(false);
        let next = app.access.session;
        app.observe(next, Event::Verified(UNIX_EPOCH), UNIX_EPOCH);
        app.observe(old, Event::Revoked, UNIX_EPOCH);
        app.expect_access(true);
        app.observe(next, Event::Revoked, UNIX_EPOCH);
        app.expect_access(false);
    }
}

#[test]
fn approval_after_expiration_reenables_the_rules_without_another_prompt() {
    for platform in DESKTOPS {
        let mut store = Store {
            trial_start: Some(UNIX_EPOCH),
            ..Store::default()
        };
        let mut app = store.offline(platform, UNIX_EPOCH);
        let session = app.access.session;
        let id = store.request(&mut app, Buy);
        store.resolve(&mut app, id, Pending);
        app.expect_access(true);
        app.observe(session, Event::Check, UNIX_EPOCH + LENGTH);
        app.expect_access(false);
        assert!(app.access.request(Buy).is_none());
        store.update(&mut app, Owned);
        app.expect_access(true);
        store
            .offline(platform, UNIX_EPOCH + LENGTH)
            .expect_access(true);
        store.update(&mut app, Revoked);
        app.expect_access(false);
        assert_eq!(store.prompts, [Buy]);
    }
}

#[test]
fn a_refund_does_not_consume_or_extend_the_trial() {
    for platform in DESKTOPS {
        let mut store = Store {
            trial_start: Some(UNIX_EPOCH),
            ..Store::default()
        };
        let mut app = store.offline(platform, UNIX_EPOCH);
        let session = app.access.session;
        store.update(&mut app, Owned);
        app.expect_access(true);
        assert_eq!(app.edition().trial(), Trial::Unknown);
        store.update(&mut app, Revoked);
        app.expect_access(true);
        let later = UNIX_EPOCH + SECOND;
        app.observe(session, Event::Verified(later), later);
        assert_eq!(app.edition().trial().deadline(), Some(UNIX_EPOCH + LENGTH));
        app.observe(session, Event::Check, UNIX_EPOCH + LENGTH);
        app.expect_access(false);
    }
}

#[test]
fn no_access_before_the_start_or_after_an_observed_expiration() {
    for platform in DESKTOPS {
        let start = UNIX_EPOCH + LENGTH;
        let store = Store {
            trial_start: Some(start),
            ..Store::default()
        };
        store.offline(platform, start - SECOND).expect_access(false);
        let mut app = store.offline(platform, start);
        let session = app.access.session;
        app.expect_access(true);
        app.observe(session, Event::Check, start + LENGTH);
        app.expect_access(false);
        app.observe(session, Event::Verified(start), start);
        app.expect_access(false);
        app.observe(session, Event::Offer("$1.00"), start);
        assert_eq!(app.edition().trial(), Trial::Ended);
    }
}

#[test]
fn an_old_account_reply_cannot_delay_the_current_deadline() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let old = app.access.session;
        app.access.switch_account();
        let current = app.access.session;
        let start = UNIX_EPOCH + LENGTH;
        let end = start + LENGTH;
        app.observe(current, Event::Verified(start), start);
        app.observe(old, Event::Revoked, end - SECOND);
        app.expect_access(true);
        // No separate timer fired while the device slept. Only the time of
        // this delivery is relevant to the current account.
        app.observe(old, Event::Verified(end), end);
        app.expect_access(false);
        assert_eq!(app.edition().trial(), Trial::Ended);
    }
}

#[cfg(windows)]
mod windows;
