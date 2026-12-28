//! Links that a page in a browser holds. The browser starts `viareto-cli` for
//! the question, and that asks here.

use std::collections::BTreeMap;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use viareto_core::held::{Ask, Held, Reply, Sent, Verdict};
use viareto_core::link::Link;
use viareto_core::ports::{HeldKeys as _, Launcher, NotOpened, Place, PortError};
use viareto_core::request::{Channel, Force, Source, SourceApp};
use viareto_core::target::{AppId, OpenOptions, ProfileId};
use viareto_core::{say, text};
use viareto_system::System;
use viareto_system::handover::{Asker, Question};

use crate::app::Message;
use crate::work::Arrival;

/// After this time the page hears that it has to wait for the user. Without a
/// word it opens its link itself.
const A_MOMENT: Duration = Duration::from_millis(800);

/// What is known about the pages, for every thread.
#[derive(Default)]
pub struct Pages(Mutex<Known>);

#[derive(Default)]
struct Known {
    sent: Sent,
    /// The profile of an installation of the extension. It shows when a link
    /// that was sent to a profile arrives there.
    profiles: BTreeMap<String, (AppId, ProfileId)>,
}

/// The ones of this application.
pub static PAGES: LazyLock<Pages> = LazyLock::new(Pages::default);

impl Pages {
    fn with<T>(&self, work: impl FnOnce(&mut Known) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Notes a link that Viareto has sent to this browser itself, if it is one.
    fn has_sent(&self, browser: &AppId, link: &Link, install: &str) -> bool {
        self.with(|known| {
            let Some(profile) = known.sent.take(browser, link, Instant::now()) else {
                return false;
            };
            if let Some(profile) = profile.filter(|_| !install.is_empty()) {
                let place = (browser.clone(), profile.itself());
                known.profiles.insert(install.to_owned(), place);
            }
            true
        })
    }

    fn profile(&self, browser: &AppId, install: &str) -> Option<ProfileId> {
        self.with(|known| {
            let (of, profile) = known.profiles.get(install)?;
            (of == browser).then(|| profile.clone())
        })
    }

    /// Answers one question. `inbox` takes a link that the rules decide about.
    pub fn answer(&self, question: Question, asker: &Asker, inbox: &Sender<Message>) {
        let failed = |why: fn() -> String| {
            asker.say(&Reply::Failed {
                why: text::english(why),
            });
        };
        let (text, install, container, is_arrival) = match &question.ask {
            Ask::Link {
                link,
                install,
                container,
                ..
            } => (link, install, *container, false),
            Ask::Arrived { link, install } => (link, install, None, true),
            Ask::Sites | Ask::Container { .. } | Ask::Opened { .. } => {
                return failed(|| say!("page-local"));
            }
        };
        let Some(link) = Link::parse(text).ok().filter(Link::is_web) else {
            return failed(|| say!("page-no-link"));
        };
        let Source::Known(browser) = &question.source else {
            return failed(|| say!("page-no-browser"));
        };
        let stay = Reply::Stay {
            link: link.to_string(),
        };
        if self.has_sent(&browser.id, &link, install) || is_arrival {
            return asker.say(&stay);
        }
        let Some(left) = question.ask.time_left(SystemTime::now()) else {
            return asker.say(&stay);
        };
        let (say, verdict) = channel();
        let held = Held::new(
            browser.id.clone(),
            self.profile(&browser.id, install),
            container,
            move |verdict| {
                // The page is gone when nobody listens.
                let _ = say.send(verdict);
            },
        );
        let arrival = arrival(&link, browser, held);
        if inbox.send(Message::Arrived(arrival)).is_err() {
            return failed(|| say!("page-ending"));
        }
        let verdict = match verdict.recv_timeout(A_MOMENT.min(left)) {
            Err(RecvTimeoutError::Timeout) => {
                asker.say(&Reply::Wait);
                verdict.recv().ok()
            }
            verdict => verdict.ok(),
        };
        asker.say(&match verdict {
            Some(Verdict::Stay(link)) => Reply::Stay {
                link: link.to_string(),
            },
            Some(Verdict::Leave) => Reply::Leave,
            None => stay,
        });
    }
}

fn arrival(link: &Link, browser: &SourceApp, held: Held) -> Arrival {
    Arrival {
        texts: vec![link.to_string()],
        channel: Channel::Page,
        keys: System::default().held(),
        source: Source::Known(browser.clone()),
        force: Force::default(),
        // A click on a page is what brings the question.
        clicked: true,
        held: Some(held),
    }
}

/// Starts browsers and notes what they get, before they can ask about it.
pub struct Noting<'a> {
    pub launcher: &'a dyn Launcher,
    pub pages: &'a Pages,
}

impl Launcher for Noting<'_> {
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened> {
        self.pages
            .with(|known| known.sent.note(place, links, Instant::now()));
        self.launcher.open(place, links, options)
    }

    fn open_with_handler(&self, link: &Link) -> Result<(), PortError> {
        self.launcher.open_with_handler(link)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::{FakeSystem, browser, profile};
    use viareto_core::request::Confidence;
    use viareto_core::target::Family;

    fn work() -> Place {
        let mut chrome = browser("chrome", "Chrome", Family::Chromium);
        chrome.profiles = vec![profile("Default", "Home"), profile("Profile 1", "Work")];
        Place::Browser {
            browser: chrome,
            profile: Some(ProfileId::new("Profile 1")),
        }
    }

    #[test]
    fn a_profile_is_known_after_a_link_has_come_there() {
        let (pages, system) = (Pages::default(), FakeSystem::with_browsers());
        let (chrome, link) = (
            AppId::new("chrome"),
            Link::parse("https://a.example/").unwrap(),
        );
        assert_eq!(pages.profile(&chrome, "one"), None);
        assert!(!pages.has_sent(&chrome, &link, "one"));
        let noting = Noting {
            launcher: &system,
            pages: &pages,
        };
        let links = std::slice::from_ref(&link);
        noting
            .open(&work(), links, &OpenOptions::default())
            .unwrap();
        assert_eq!(system.opened().len(), 1);
        assert!(pages.has_sent(&chrome, &link, "one"));
        assert!(
            !pages.has_sent(&chrome, &link, "one"),
            "each link counts once"
        );
        let profile = Some(ProfileId::new("Profile 1"));
        assert_eq!(pages.profile(&chrome, "one"), profile);
        assert_eq!(pages.profile(&chrome, "two"), None);
        assert_eq!(pages.profile(&"firefox".into(), "one"), None);
    }

    #[test]
    fn a_question_becomes_an_arrival_with_a_page_that_waits() {
        let link = Link::parse("https://a.example/").unwrap();
        let chrome = SourceApp {
            id: "chrome".into(),
            name: "Chrome".to_owned(),
            confidence: Confidence::Certain,
        };
        let (say, answer) = channel();
        let held = Held::new("chrome".into(), None, None, move |verdict| {
            let _ = say.send(verdict);
        });
        let arrival = arrival(&link, &chrome, held);
        assert_eq!(arrival.channel, Channel::Page);
        assert_eq!(arrival.source, Source::Known(chrome));
        // Whoever loses the arrival leaves the tab as it is.
        drop(arrival);
        assert_eq!(answer.recv(), Ok(Verdict::Leave));
    }
}
