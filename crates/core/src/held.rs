//! A link that a page in a browser holds while Viareto decides.
//!
//! The extension stops a click on a link to a named site and asks. There are
//! two answers, and one of them always comes: the page opens in its tab, or
//! the tab keeps what it has. `docs/browser-extension.md` describes the way.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::link::Link;
use crate::ports::Place;
use crate::rules::{MatcherKind, Rule};
use crate::target::{AppId, ProfileId, Target};

/// What the page does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// Open this link in the tab. It can have changed on the way.
    Stay(Link),
    /// Keep the tab as it is. The link has opened elsewhere, or the user gave
    /// it up.
    Leave,
}

type Say = Box<dyn FnOnce(Verdict) + Send>;

struct Hold {
    browser: AppId,
    profile: Option<ProfileId>,
    container: Option<u32>,
    say: Mutex<Option<Say>>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        let say = self.say.get_mut().unwrap_or_else(PoisonError::into_inner);
        if let Some(say) = say.take() {
            say(Verdict::Leave);
        }
    }
}

/// The page that waits. When nobody holds this any more, the page has its
/// answer.
#[derive(Clone)]
pub struct Held(Arc<Hold>);

impl Held {
    /// `profile` is the one of the page, when it is known, and `container` the
    /// one of Firefox that its tab is in.
    pub fn new(
        browser: AppId,
        profile: Option<ProfileId>,
        container: Option<u32>,
        say: impl FnOnce(Verdict) + Send + 'static,
    ) -> Held {
        Held(Arc::new(Hold {
            browser,
            profile,
            container,
            say: Mutex::new(Some(Box::new(say))),
        }))
    }

    /// Answers. Only the first answer counts.
    pub fn say(&self, verdict: Verdict) {
        let mut say = self.0.say.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(say) = say.take() {
            say(verdict);
        }
    }

    /// Whether the page is in this place, so that nothing has to be started.
    /// A page whose profile nobody knows is not in one of several. A place
    /// that names no container is the whole profile.
    pub fn is_in(&self, place: &Place) -> bool {
        let Place::Browser { browser, profile } = place else {
            return false;
        };
        let container = profile.as_ref().and_then(ProfileId::container);
        let itself = profile.as_ref().map(ProfileId::itself);
        browser.id == self.0.browser
            && (container.is_none() || container == self.0.container)
            && (itself.is_none() || !browser.has_several_profiles() || itself == self.0.profile)
    }
}

impl fmt::Debug for Held {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Held({})", self.0.browser)
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// How long a browser may take until its page asks about a link that Viareto
/// has sent there.
const SOON: Duration = Duration::from_secs(60);

/// The links that Viareto has just sent to a browser. A page that asks about
/// one of them gets it, or the link would go around.
#[derive(Debug, Default)]
pub struct Sent(Vec<(AppId, Option<ProfileId>, String, Instant)>);

impl Sent {
    pub fn note(&mut self, place: &Place, links: &[Link], now: Instant) {
        self.0
            .retain(|(.., at)| now.saturating_duration_since(*at) < SOON);
        let Place::Browser { browser, profile } = place else {
            return;
        };
        let links = links.iter().map(|link| {
            let link = link.to_string();
            (browser.id.clone(), profile.clone(), link, now)
        });
        self.0.extend(links);
    }

    /// Whether Viareto has sent this link to this browser, with the profile
    /// that it named. Each link counts once.
    pub fn take(
        &mut self,
        browser: &AppId,
        link: &Link,
        now: Instant,
    ) -> Option<Option<ProfileId>> {
        let link = link.as_str();
        let at = self.0.iter().position(|(to, _, sent, at)| {
            to == browser && sent == link && now.saturating_duration_since(*at) < SOON
        })?;
        Some(self.0.remove(at).1)
    }
}

/// What the extension asks, as the browser hands it over.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum Ask {
    /// Where does this link go?
    Link {
        link: String,
        /// The number of the installation in the profile, which it made up.
        #[serde(default)]
        install: String,
        /// The container of Firefox that the page is in.
        #[serde(default)]
        container: Option<u32>,
        /// When the page gives up and opens its link itself, in milliseconds
        /// since 1970.
        until: u64,
    },
    /// This link came from outside of a page and stays.
    Arrived {
        link: String,
        #[serde(default)]
        install: String,
    },
    /// Which sites do the rules send elsewhere?
    Sites,
    /// Firefox has started the extension with this number. What has it to
    /// open?
    Container { token: String },
    /// The links of the last answer are open, or not one of them is.
    Opened {
        #[serde(default)]
        error: Option<String>,
    },
}

/// An answer needs this long at most to reach the page.
const WAY_BACK: Duration = Duration::from_millis(300);

impl Ask {
    /// How long an answer can take, or nothing when it would come too late.
    /// Then nobody may open the link, because the page does it itself.
    pub fn time_left(&self, now: SystemTime) -> Option<Duration> {
        let Ask::Link { until, .. } = self else {
            return Some(Duration::MAX);
        };
        let until = UNIX_EPOCH.checked_add(Duration::from_millis(*until))?;
        let left = until.duration_since(now).ok()?;
        left.checked_sub(WAY_BACK).filter(|left| !left.is_zero())
    }
}

/// What the extension gets.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "answer", rename_all = "kebab-case")]
pub enum Reply {
    Stay {
        link: String,
    },
    Leave,
    /// The user is being asked. Another answer follows.
    Wait,
    Sites {
        sites: Vec<String>,
    },
    /// The program has noted it.
    Done,
    /// Open these links in this container. Without links it is an empty tab.
    Open {
        links: Vec<String>,
        container: u32,
        background: bool,
    },
    /// Everything that the extension does not know how to handle means that
    /// the page opens in its tab.
    Failed {
        why: String,
    },
}

/// The hosts that the rules send to another place than this browser, each
/// once and in the order of the rules.
pub fn sites(rules: &[Rule], browser: Option<&AppId>) -> Vec<String> {
    let mut sites: Vec<String> = Vec::new();
    let is_elsewhere = |target: &Target| match target {
        // No link goes there yet.
        Target::Absent => false,
        Target::Browser(target) => target.profile.is_some() || Some(&target.browser) != browser,
        _ => true,
    };
    for rule in rules {
        if !rule.enabled || !is_elsewhere(&rule.target) {
            continue;
        }
        for matcher in &rule.matchers {
            if !matches!(matcher.kind, MatcherKind::Domain | MatcherKind::Hostname) {
                continue;
            }
            for value in &matcher.values {
                let host = crate::link::HostPattern::parse(value);
                let host = host.map(|host| host.host().to_owned());
                if let Some(host) = host.filter(|host| !sites.contains(host)) {
                    sites.push(host);
                }
            }
        }
    }
    sites
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::{browser, container, profile};
    use crate::rules::Matcher;
    use crate::target::Family;
    use std::sync::mpsc;

    fn link(text: &str) -> Link {
        Link::parse(text).unwrap()
    }

    fn chrome(profile_id: Option<&str>) -> Place {
        let mut chrome = browser("chrome", "Chrome", Family::Chromium);
        chrome.profiles = vec![profile("Default", "Home"), profile("Profile 1", "Work")];
        Place::Browser {
            browser: chrome,
            profile: profile_id.map(ProfileId::new),
        }
    }

    fn page(profile: Option<&str>) -> (Held, mpsc::Receiver<Verdict>) {
        let (sender, receiver) = mpsc::channel();
        let say = move |verdict| {
            let _ = sender.send(verdict);
        };
        let profile = profile.map(ProfileId::new);
        (Held::new("chrome".into(), profile, None, say), receiver)
    }

    #[test]
    fn a_page_is_in_its_container_and_in_the_browser_around_it() {
        let mut firefox = browser("firefox", "Firefox", Family::Firefox);
        firefox.profiles = vec![profile("a", "default"), container("a", 2, "Work", "orange")];
        let place = |id: Option<&str>| Place::Browser {
            browser: firefox.clone(),
            profile: id.map(ProfileId::new),
        };
        let page = |container| Held::new("firefox".into(), None, container, |_| {});
        let work = place(Some("a#container=2"));
        assert!(page(Some(2)).is_in(&work) && page(Some(2)).is_in(&place(None)));
        assert!(!page(Some(3)).is_in(&work) && !page(None).is_in(&work));
        assert!(page(None).is_in(&place(None)));
    }

    #[test]
    fn a_page_gets_one_answer_whatever_happens() {
        let (held, answer) = page(None);
        let other = held.clone();
        held.say(Verdict::Stay(link("https://a.example/")));
        other.say(Verdict::Leave);
        drop((held, other));
        let answers: Vec<Verdict> = answer.iter().collect();
        assert_eq!(answers, [Verdict::Stay(link("https://a.example/"))]);

        let (held, answer) = page(None);
        let other = held.clone();
        drop(held);
        assert!(answer.try_recv().is_err());
        drop(other);
        assert_eq!(answer.recv(), Ok(Verdict::Leave));
    }

    #[test]
    fn a_page_is_in_its_browser_and_in_a_profile_that_is_known() {
        let (unknown, _keep) = page(None);
        assert!(unknown.is_in(&chrome(None)));
        assert!(!unknown.is_in(&chrome(Some("Profile 1"))));
        let (work, _keep) = page(Some("Profile 1"));
        assert!(work.is_in(&chrome(Some("Profile 1"))));
        assert!(!work.is_in(&chrome(Some("Default"))));
        let other = Place::Browser {
            browser: browser("firefox", "Firefox", Family::Firefox),
            profile: None,
        };
        assert!(!work.is_in(&other));
        let Place::Browser { mut browser, .. } = chrome(None) else {
            unreachable!()
        };
        assert!(!work.is_in(&Place::Private {
            browser: browser.clone()
        }));
        // With one profile there is no other place.
        browser.profiles.truncate(1);
        let profile = Some(ProfileId::new("Default"));
        assert!(unknown.is_in(&Place::Browser { browser, profile }));
    }

    #[test]
    fn a_link_that_viareto_has_sent_is_known_once() {
        let (mut sent, now) = (Sent::default(), Instant::now());
        let one = link("https://a.example/x");
        sent.note(&chrome(Some("Profile 1")), std::slice::from_ref(&one), now);
        assert_eq!(sent.take(&"firefox".into(), &one, now), None);
        assert_eq!(
            sent.take(&"chrome".into(), &link("https://a.example/y"), now),
            None
        );
        let profile = Some(ProfileId::new("Profile 1"));
        assert_eq!(sent.take(&"chrome".into(), &one, now), Some(profile));
        assert_eq!(sent.take(&"chrome".into(), &one, now), None);
        sent.note(&chrome(None), std::slice::from_ref(&one), now);
        assert_eq!(sent.take(&"chrome".into(), &one, now + SOON), None);
    }

    #[test]
    fn the_rules_propose_the_sites_that_belong_elsewhere() {
        let rule = |kind, value: &str, target| {
            let mut rule = Rule::new("a", "a", target);
            rule.matchers = vec![Matcher::new(kind, &[value])];
            rule
        };
        let mut off = rule(MatcherKind::Domain, "off.example", Target::Prompt);
        off.enabled = false;
        let rules = [
            rule(MatcherKind::Domain, "a.example", Target::browser("firefox")),
            rule(
                MatcherKind::Domain,
                "here.example",
                Target::browser("chrome"),
            ),
            rule(
                MatcherKind::Hostname,
                "www.b.example:8080",
                Target::profile("chrome", "Profile 1"),
            ),
            rule(MatcherKind::Contains, "x", Target::browser("firefox")),
            rule(MatcherKind::Hostname, "a.example", Target::Prompt),
            off,
        ];
        let chrome = AppId::new("chrome");
        assert_eq!(sites(&rules, Some(&chrome)), ["a.example", "b.example"]);
        assert_eq!(sites(&rules, None).len(), 3);
    }

    #[test]
    fn the_messages_have_the_form_that_the_extension_knows() {
        let ask = r#"{ "ask": "link", "link": "https://a.example/", "until": 5000 }"#;
        let ask: Ask = serde_json::from_str(ask).unwrap();
        let expected = Ask::Link {
            link: "https://a.example/".to_owned(),
            install: String::new(),
            container: None,
            until: 5000,
        };
        assert_eq!(ask, expected);
        let at = |time| UNIX_EPOCH + Duration::from_millis(time);
        assert_eq!(ask.time_left(at(3000)), Some(Duration::from_millis(1700)));
        for late in [4700, 5000, 9000] {
            assert_eq!(ask.time_left(at(late)), None, "{late}");
        }
        let ask: Ask = serde_json::from_str(r#"{ "ask": "sites" }"#).unwrap();
        assert_eq!(ask, Ask::Sites);
        assert!(serde_json::from_str::<Ask>(r#"{ "ask": "other" }"#).is_err());
        let text = |reply: Reply| serde_json::to_string(&reply).unwrap();
        let link = "https://a.example/".to_owned();
        assert_eq!(
            text(Reply::Stay { link }),
            r#"{"answer":"stay","link":"https://a.example/"}"#
        );
        assert_eq!(text(Reply::Leave), r#"{"answer":"leave"}"#);
        assert_eq!(text(Reply::Wait), r#"{"answer":"wait"}"#);
        let open = Reply::Open {
            links: Vec::new(),
            container: 2,
            background: false,
        };
        let expected = r#"{"answer":"open","links":[],"container":2,"background":false}"#;
        assert_eq!(text(open), expected);
        let opened: Ask = serde_json::from_str(r#"{ "ask": "opened", "error": null }"#).unwrap();
        assert_eq!(opened, Ask::Opened { error: None });
    }
}
