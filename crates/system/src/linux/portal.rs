//! Requests to the desktop through its portal.
//!
//! A program in a sandbox cannot change the desktop's files, so it asks. The
//! answer comes as a signal of its own, because the desktop may ask the user
//! first.
//! <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html>

use std::collections::HashMap;
use std::fmt;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;
use viareto_core::word;

use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::zvariant::{DynamicType, OwnedObjectPath, OwnedValue};

pub const PORTAL: &str = "org.freedesktop.portal.Desktop";
pub const PLACE: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// What a request ends with, by name.
pub type Results = HashMap<String, OwnedValue>;

/// Why a request has no results.
#[derive(Debug)]
pub enum Refusal {
    /// The user or a rule of the desktop said no.
    Denied,
    /// The question went away without an answer.
    Ended,
    /// Nobody answered in time.
    NoAnswer,
    /// There is no such portal, or it reported an error.
    Failed(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Denied => formatter.write_str(word!("linux-denied")),
            Refusal::Ended => formatter.write_str(word!("linux-ended-question")),
            Refusal::NoAnswer => formatter.write_str(word!("linux-no-answer")),
            Refusal::Failed(why) => {
                formatter.write_str(&viareto_core::say!("linux-portal-error", why = why))
            }
        }
    }
}

impl From<zbus::Error> for Refusal {
    fn from(error: zbus::Error) -> Refusal {
        Refusal::Failed(error.to_string())
    }
}

/// Calls a method that answers with a request, and waits for the end of the
/// request.
pub fn ask<A>(
    bus: &Connection,
    interface: &str,
    method: &str,
    arguments: &A,
    patience: Duration,
) -> Result<Results, Refusal>
where
    A: serde::Serialize + DynamicType,
{
    // The answer can be there before the method returns, so the signals of
    // every request are kept from here on.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(REQUEST)?
        .member("Response")?
        .build();
    let mut signals = MessageIterator::for_match_rule(rule, bus, None)?;
    let reply = bus.call_method(Some(PORTAL), PLACE, Some(interface), method, arguments)?;
    let request: OwnedObjectPath = reply.body().deserialize()?;

    let (sender, answers) = channel();
    let own = request.clone();
    thread::spawn(move || {
        let answer = signals.find_map(|message| {
            let message = message.ok()?;
            let is_own = message.header().path().is_some_and(|path| *path == *own);
            is_own.then(|| message.body().deserialize::<(u32, Results)>())
        });
        let _ = sender.send(answer);
    });
    match answers.recv_timeout(patience) {
        Ok(Some(Ok((0, results)))) => Ok(results),
        Ok(Some(Ok((1, _)))) => Err(Refusal::Denied),
        Ok(Some(Ok(_))) => Err(Refusal::Ended),
        Ok(Some(Err(error))) => Err(error.into()),
        Ok(None) | Err(RecvTimeoutError::Disconnected) => {
            Err(Refusal::Failed(viareto_core::say!("linux-disconnected")))
        }
        Err(RecvTimeoutError::Timeout) => {
            // The question goes away with the request.
            let _ = bus.call_method(Some(PORTAL), &request, Some(REQUEST), "Close", &());
            Err(Refusal::NoAnswer)
        }
    }
}
