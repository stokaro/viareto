//! Runs a script of the user on one link, for the route and for the editor
//! that tries it.

use std::time::Duration;

use crate::link::Link;
use crate::ports::{Ports, ScriptError, ScriptInput};
use crate::request::SourceApp;
use crate::say;

/// How long one script may run.
pub const DEADLINE: Duration = Duration::from_millis(500);

/// What came of a run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ran {
    /// The link that the script left, or why the one before it stays.
    pub link: Result<Link, String>,
    /// What the script wrote, also when it failed later.
    pub console: Vec<String>,
}

pub fn run(ports: Ports<'_>, script: &str, link: &Link, source: Option<&SourceApp>) -> Ran {
    let started = ports.clock.now();
    let output = ports.scripts.run(ScriptInput {
        script,
        link,
        source,
        deadline: DEADLINE,
    });
    let late = ports.clock.now().saturating_sub(started) > DEADLINE;
    let link = match output.link {
        Ok(_) if late => Err(ScriptError::TimedOut.to_string()),
        Ok(text) => Link::parse(&text).map_err(|error| {
            say!(
                "script-bad-link",
                text = format!("{text:?}"),
                error = error.to_string()
            )
        }),
        Err(error) => Err(error.to_string()),
    };
    Ran {
        link,
        console: output.console,
    }
}
