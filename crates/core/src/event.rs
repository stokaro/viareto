//! What happened to a link, for the log and for `viareto-cli route`.
//!
//! Events exist only while someone listens. Without a listener the pipeline
//! never builds one, so they cost nothing.

use std::fmt;
use std::time::Duration;

use serde::Serialize;

use crate::link::Link;
use crate::modes::Why;
use crate::ports::Clock;
use crate::request::{Channel, Key, RequestId, Source};
use crate::route::Picked;
use crate::target::{OpenOptions, Target};
use crate::{say, word};

/// A step of the pipeline.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// Take the destination out of a redirect wrapper, without the network.
    Unwrap,
    /// Follow a shortened link over the network.
    Expand,
    /// Remove tracking parameters.
    Clean,
    /// The user's script for every link.
    Script,
    /// The user's rules and the built-in rules for desktop apps.
    Rules,
    /// The script of the rule that matched.
    RuleScript,
    /// Upgrade http to https.
    Https,
    /// The user has changed the link in the picker.
    Edit,
    /// Hand the link to its destination.
    Open,
}

impl Stage {
    /// The order of the pipeline.
    pub const ORDER: [Stage; 9] = [
        Stage::Unwrap,
        Stage::Expand,
        Stage::Clean,
        Stage::Script,
        Stage::Rules,
        Stage::RuleScript,
        Stage::Https,
        Stage::Edit,
        Stage::Open,
    ];

    /// What the stage did to a link that it changed.
    pub const fn done(self) -> &'static str {
        match self {
            Stage::Unwrap => "unwrapped",
            Stage::Expand => "expanded",
            Stage::Clean => "cleaned",
            Stage::Script => "changed by the script",
            Stage::RuleScript => "changed by the rule's script",
            Stage::Https => "moved to HTTPS",
            Stage::Edit => "changed by you in the picker",
            Stage::Rules | Stage::Open => "changed",
        }
    }
}

/// Why a link goes where it goes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "because", rename_all = "kebab-case")]
pub enum Reason {
    /// No rule handled the link.
    Primary,
    /// The key for the alternative browser was held.
    Alternative { key: Key },
    /// The browser extension sent the link, and the settings or the key say
    /// that such a link asks.
    Extension,
    /// A rule of the user matched.
    Rule { id: String, name: String },
    /// The link belongs to a service of the page Apps.
    Service { key: String, name: String },
    /// The sender of the request named the destination.
    Requested,
    /// The user chose it in the picker.
    Chosen,
    /// The destination before it could not be used.
    Fallback { from: String, error: String },
}

/// The words that come after "because".
impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::Primary => formatter.write_str(word!("reason-primary")),
            Reason::Alternative { key } => {
                formatter.write_str(&say!("reason-alternative", key = key.key()))
            }
            Reason::Extension => formatter.write_str(word!("reason-extension")),
            Reason::Rule { name, .. } => formatter.write_str(&say!("reason-rule", name = name)),
            Reason::Service { name, .. } => {
                formatter.write_str(&say!("reason-service", name = name))
            }
            Reason::Requested => formatter.write_str(word!("reason-requested")),
            Reason::Chosen => formatter.write_str(word!("reason-chosen")),
            Reason::Fallback { from, error } => {
                formatter.write_str(&say!("reason-fallback", from = from, error = error))
            }
        }
    }
}

/// Something that happened to one link.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum EventKind {
    Received {
        link: Link,
        channel: Channel,
        source: Source,
    },
    /// The mode that decides about the link, if the user has any.
    InMode {
        name: String,
        why: Why,
    },
    /// A stage changed the link.
    Changed {
        stage: Stage,
        before: Link,
        after: Link,
        /// How, in a few words: the wrapper, the parameters, the server.
        #[serde(skip_serializing_if = "String::is_empty")]
        how: String,
    },
    /// A stage was skipped. The link goes on as it was.
    StageFailed {
        stage: Stage,
        error: String,
    },
    /// A line a script wrote to its console.
    Console {
        stage: Stage,
        line: String,
    },
    /// The browser gets the link as it arrived, because the user wants the
    /// protection service to see it.
    KeptProtected {
        link: Link,
    },
    RuleMatched {
        id: String,
        name: String,
        /// The organization that has made the rule.
        #[serde(skip_serializing_if = "Option::is_none")]
        managed_by: Option<String>,
        /// The value that matched, if the rule has link matchers.
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    /// A rule matched and cannot be used for this link.
    RuleSkipped {
        id: String,
        name: String,
        why: String,
    },
    /// The link belongs to a service, and its app or the user's choice for it
    /// can take the link.
    ServiceMatched {
        key: String,
        name: String,
    },
    /// The link belongs to a service, and goes on to the next rule.
    ServiceSkipped {
        key: String,
        name: String,
        why: String,
    },
    /// The system cannot do what an option asks for.
    OptionDropped {
        option: &'static str,
        why: String,
    },
    /// The destination names several browsers, and this one gets the link.
    Picked {
        /// What the user chose, such as the running browser.
        from: String,
        name: String,
        #[serde(flatten)]
        why: Picked,
    },
    /// Where the link goes. `link` is what the destination gets.
    Decided {
        link: Link,
        to: Target,
        name: String,
        options: OpenOptions,
        reason: Reason,
    },
    /// The picker has the link.
    Asked,
    Opened {
        name: String,
    },
    /// The page that the user clicked on opens it in its own tab.
    Stayed {
        name: String,
    },
    /// An automation got the link and ended without an error.
    Ran {
        name: String,
    },
    /// A rule has kept the link from opening.
    Dropped,
    /// A rule has put the link on the clipboard.
    Copied,
    /// A destination could not be used.
    TargetFailed {
        name: String,
        error: String,
    },
    /// The link did not open anywhere.
    NotOpened {
        error: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    pub request: RequestId,
    /// The position of the link in its request, from zero.
    pub index: usize,
    /// Time since the process started, in milliseconds.
    #[serde(serialize_with = "milliseconds")]
    pub at: Duration,
    #[serde(flatten)]
    pub kind: EventKind,
}

fn milliseconds<S: serde::Serializer>(at: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64((at.as_secs_f64() * 1_000_000.0).round() / 1000.0)
}

/// Receives events while a log is open.
pub trait Listener {
    fn event(&self, event: Event);
}

/// A listener that keeps everything, for a dry run and for tests.
#[derive(Default)]
pub struct Recorder(std::cell::RefCell<Vec<Event>>);

impl Recorder {
    pub fn into_events(self) -> Vec<Event> {
        self.0.into_inner()
    }

    pub fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

impl Listener for Recorder {
    fn event(&self, event: Event) {
        self.0.borrow_mut().push(event);
    }
}

/// The events of one link.
#[derive(Clone, Copy)]
pub(crate) struct Trail<'a> {
    pub listener: Option<&'a dyn Listener>,
    pub clock: &'a dyn Clock,
    pub request: RequestId,
    pub index: usize,
}

impl Trail<'_> {
    /// Reports an event. The closure runs only when someone listens.
    pub fn report(&self, kind: impl FnOnce() -> EventKind) {
        if let Some(listener) = self.listener {
            listener.event(Event {
                request: self.request,
                index: self.index,
                at: self.clock.now(),
                kind: kind(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeSystem;

    #[test]
    fn an_event_is_not_built_without_a_listener() {
        let clock = FakeSystem::default();
        let trail = Trail {
            listener: None,
            clock: &clock,
            request: RequestId::next(),
            index: 0,
        };
        trail.report(|| unreachable!("nobody listens"));

        let recorder = Recorder::default();
        Trail {
            listener: Some(&recorder),
            ..trail
        }
        .report(|| EventKind::Asked);
        assert_eq!(recorder.into_events().len(), 1);
    }

    #[test]
    fn an_event_is_a_flat_record() {
        let clock = FakeSystem::default();
        clock.now.set(Duration::from_micros(1500));
        let recorder = Recorder::default();
        Trail {
            listener: Some(&recorder),
            clock: &clock,
            request: RequestId::next(),
            index: 2,
        }
        .report(|| EventKind::Opened {
            name: "Firefox".to_owned(),
        });
        let value = serde_json::to_value(&recorder.into_events()[0]).unwrap();
        assert_eq!(value["event"], "opened");
        assert_eq!(value["name"], "Firefox");
        assert_eq!(value["index"], 2);
        assert_eq!(value["at"], 1.5);
    }
}
