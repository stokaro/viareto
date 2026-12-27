//! `open`, `start`, `primary` and `alternative`: what the menus of the
//! application do.

use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use viareto_core::feature::Platform;
use viareto_core::history;
use viareto_core::link::{Link, LinkError};
use viareto_core::modes::from_millis;
use viareto_core::named::{Named, NotFound};
use viareto_core::ports::{Catalog as _, Place, Ports, ProcessClock};
use viareto_core::request::{Channel, Force, Request, Source};
use viareto_core::route::{Deed, Destination, Report, Router, resolve, usable};
use viareto_core::rules::Rules;
use viareto_core::settings::Settings;
use viareto_core::target::{Target, Way};
use viareto_script::Scripts;
use viareto_system::handover::{self, Click, Sent};
use viareto_system::{BriefClipboard, System, Web};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, modes, pretty};

impl From<NotFound> for Failure {
    fn from(why: NotFound) -> Failure {
        Failure::NotFound(why.to_string())
    }
}

pub fn platform() -> Result<Platform, Failure> {
    viareto_system::host().ok_or_else(|| Failure::Failed("this system is not supported".to_owned()))
}

/// The place that `--app`, `--profile` and `--private` name.
fn named(arguments: &Parsed) -> Result<Option<Named>, Failure> {
    let profile = arguments.value("--profile").map(str::to_owned);
    let private = arguments.has("--private");
    let usage = |why: &str| Err(Failure::Usage(why.to_owned()));
    let Some(app) = arguments.value("--app") else {
        return match (profile, private) {
            (Some(_), _) => usage("--profile needs --app"),
            (None, true) => usage("--private needs --app"),
            (None, false) => Ok(None),
        };
    };
    if private && profile.is_some() {
        return usage(
            "a private window has no profile, so --private and --profile exclude each other",
        );
    }
    Ok(Some(Named {
        app: app.to_owned(),
        profile,
        private,
    }))
}

/// Calls the work with a router over the real system.
pub fn with_router<T>(
    settings: &Settings,
    platform: Platform,
    work: impl FnOnce(&Router<'_>, &System) -> T,
) -> T {
    let system = System::default();
    let rules = Rules::compile(&settings.rules);
    let now = settings.in_force(SystemTime::now(), &system);
    let router = Router {
        settings,
        now: &now,
        rules: &rules,
        ports: Ports {
            catalog: &system,
            launcher: &system,
            automations: &system,
            clipboard: &BriefClipboard,
            session: &system,
            titles: &system,
            network: &Web::default(),
            scripts: &Scripts,
            clock: &ProcessClock::default(),
        },
        platform,
        listener: None,
    };
    work(&router, &system)
}

fn link(text: &str) -> Result<Link, Failure> {
    let failed = |why: &str| Failure::Failed(format!("{text}: {why}"));
    let link = Link::from_argument(text).map_err(|error: LinkError| failed(&error.to_string()))?;
    if link.is_own() {
        return Err(failed("this is a command for the application, not a link"));
    }
    Ok(link)
}

pub fn open(arguments: &Parsed) -> Outcome {
    let named = named(arguments)?;
    let prompt = arguments.has("--prompt");
    if prompt && named.is_some() {
        return Err(Failure::Usage(
            "--prompt asks where the links open, so it excludes --app".to_owned(),
        ));
    }
    let links = arguments.operands.iter().map(|text| link(text));
    let links = links.collect::<Result<Vec<Link>, Failure>>()?;
    let platform = platform()?;
    let settings = configuration::read()?;
    let mut request = Request::new(Channel::CommandLine, links);
    request.source = Source::Unknown("the command line sent the link".to_owned());
    request.force.prompt = prompt;
    request.force.background = arguments.has("--background");
    let opened = with_router(&settings, platform, |router, system| {
        if let Some(named) = named {
            request.force.target = Some(named.find(&settings, system, platform)?.0);
        }
        Ok::<_, Failure>(open_or_ask(router, &request))
    })?;
    if settings.history.keep && !opened.report.opened.is_empty() {
        let kept = configuration::store().and_then(|store| {
            history::add(&store, SystemTime::now(), &opened.report.opened)
                .map_err(|error| Failure::Failed(error.to_string()))
        });
        if let Err(Failure::Failed(error)) = kept {
            eprintln!("viareto-cli: the history was not written: {error}");
        }
    }
    opened.outcome(arguments.has("--json"))
}

/// What became of the links of one call.
struct Opened {
    report: Report,
    /// The links that wait in the picker of the application.
    asked: Vec<Link>,
    /// The links that opened nowhere.
    lost: Vec<Link>,
    /// The links that opened in another place than the one that was named.
    elsewhere: Vec<Link>,
}

/// Opens the links. Only the running application has a picker, so it gets the
/// links that need one.
fn open_or_ask(router: &Router<'_>, request: &Request) -> Opened {
    let mut report = router.route(request);
    let mut asked = Vec::new();
    if let Some(question) = report.question.take() {
        let links = || question.decisions.iter().map(|decision| &decision.arrived);
        let background = question
            .decisions
            .iter()
            .any(|decision| decision.options.background);
        match ask(links(), background) {
            Ok(()) => asked = links().cloned().collect(),
            Err(why) => {
                report.notices.push(why);
                // A rule that wants the picker does not keep a link from
                // opening. Whoever asked for it here does not want that.
                if !request.force.prompt {
                    add(&mut report, router.open_without_picker(question));
                }
            }
        }
    }
    let mut lost = request.links.clone();
    let opened = report.opened.iter().map(|link| &link.arrived);
    let closed = report.closed.iter().map(|link| &link.arrived);
    for done in opened.chain(closed).chain(&asked) {
        if let Some(index) = lost.iter().position(|link| link == done) {
            lost.remove(index);
        }
    }
    let mut elsewhere = Vec::new();
    if let Some(wanted) = &request.force.target {
        let is_there = |place: &Option<Target>| place.as_ref().is_some_and(|it| it.is_same(wanted));
        let opened = report.opened.iter();
        elsewhere.extend(
            opened
                .filter(|link| !is_there(&link.target))
                .map(|link| link.arrived.clone()),
        );
    }
    Opened {
        report,
        asked,
        lost,
        elsewhere,
    }
}

fn add(report: &mut Report, more: Report) {
    report.opened.extend(more.opened);
    report.closed.extend(more.closed);
    for notice in more.notices {
        if !report.notices.contains(&notice) {
            report.notices.push(notice);
        }
    }
}

/// Lets the running application ask where the links open.
fn ask<'a>(links: impl Iterator<Item = &'a Link>, background: bool) -> Result<(), String> {
    let force = Force {
        prompt: true,
        background,
        ..Force::default()
    };
    let click = Click::from_command(links.map(Link::to_string).collect(), force);
    let folder = handover::folder().map_err(|error| error.to_string())?;
    match handover::send(&folder, &click) {
        Sent::Taken => Ok(()),
        Sent::NoResident => {
            Err("The picker is a window of the application, and Viareto does not run.".to_owned())
        }
        Sent::Refused(why) => Err(format!("The running Viareto did not take the links: {why}")),
    }
}

impl Opened {
    fn outcome(self, json: bool) -> Outcome {
        for notice in &self.report.notices {
            eprintln!("viareto-cli: {notice}");
        }
        let output = if json {
            pretty(&self.document())
        } else {
            let opened = self.report.opened.iter();
            let opened = opened.map(|link| {
                let went = match link.target {
                    Some(Target::Automation(_)) => "went to",
                    _ => "opened in",
                };
                format!("{} {went} {}", link.arrived, link.name)
            });
            let asked = self.asked.iter();
            let asked = asked.map(|link| format!("{link} waits in the picker"));
            let closed = self.report.closed.iter().map(|link| {
                let what = match link.deed {
                    Deed::Dropped => "was not opened",
                    Deed::Copied => "was copied",
                };
                format!("{} {what}, because {}", link.arrived, link.by)
            });
            let lines = opened.chain(closed).chain(asked);
            lines.collect::<Vec<_>>().join("\n")
        };
        let lost = self.lost.iter();
        let lost = lost.map(|link| format!("{link} did not open"));
        let elsewhere = self.elsewhere.iter();
        let elsewhere = elsewhere.map(|link| format!("{link} opened in another browser"));
        let why: Vec<String> = lost.chain(elsewhere).collect();
        if why.is_empty() {
            return Ok(output);
        }
        Err(Failure::Incomplete {
            output,
            why: why.join("\n"),
        })
    }

    fn document(&self) -> Value {
        let opened: Vec<Value> = self
            .report
            .opened
            .iter()
            .map(|link| {
                json!({
                    "link": link.arrived,
                    "opened": link.link,
                    "target": link.target,
                    "name": link.name,
                })
            })
            .collect();
        let closed = self.report.closed.iter();
        let closed: Vec<Value> = closed
            .map(|link| {
                json!({
                    "link": link.arrived,
                    "deed": match link.deed {
                        Deed::Dropped => "dropped",
                        Deed::Copied => "copied",
                    },
                })
            })
            .collect();
        json!({
            "schema_version": SCHEMA_VERSION,
            "opened": opened,
            "closed": closed,
            "asked": self.asked,
            "not_opened": self.lost,
            "messages": self.report.notices,
        })
    }
}

pub fn start(arguments: &Parsed) -> Outcome {
    let named = named(arguments)?;
    let alternative = arguments.has("--alternative");
    if alternative && named.is_some() {
        return Err(Failure::Usage(
            "--alternative and --app exclude each other".to_owned(),
        ));
    }
    let platform = platform()?;
    let settings = configuration::read()?;
    let place = with_router(&settings, platform, |router, system| {
        let started = if let Some(named) = named {
            router.start_in(named.find(&settings, system, platform)?.1)
        } else if alternative {
            router.start_in(alternative_place(router)?)
        } else {
            router.start()
        };
        started.map_err(Failure::Failed)
    })?;
    Ok(if arguments.has("--json") {
        pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "started": place.app_id(),
            "name": place.name(),
        }))
    } else {
        format!("{} was started.", place.name())
    })
}

fn alternative_place(router: &Router<'_>) -> Result<Place, Failure> {
    let destination = router.destination(router.now.alternative);
    match destination.map_err(Failure::NotFound)? {
        Destination::Place { place } => Ok(place),
        other => Err(Failure::NotFound(format!(
            "the alternative browser is {}, which cannot be started",
            other.name()
        ))),
    }
}

/// One of the two browsers that the user chooses in the menu.
#[derive(Clone, Copy)]
enum Which {
    Primary,
    Alternative,
}

pub fn primary(arguments: &Parsed) -> Outcome {
    show(Which::Primary, arguments)
}

pub fn alternative(arguments: &Parsed) -> Outcome {
    show(Which::Alternative, arguments)
}

pub fn set_primary(arguments: &Parsed) -> Outcome {
    set(Which::Primary, arguments)
}

pub fn set_alternative(arguments: &Parsed) -> Outcome {
    set(Which::Alternative, arguments)
}

fn set(which: Which, arguments: &Parsed) -> Outcome {
    let minutes = arguments.value("--for").map(minutes).transpose()?;
    let target = browser(which, arguments)?.ok_or_else(no_browser)?;
    let (now, zone) = (SystemTime::now(), System::default());
    configuration::change(|settings| match (which, minutes) {
        (Which::Primary, Some(minutes)) => settings.lend(target, now + minutes),
        (Which::Primary, None) => settings.choose_primary(target, now, &zone),
        (Which::Alternative, _) => settings.choose_alternative(target, now, &zone),
    })?;
    show(which, arguments)
}

/// The value of `--for`, up to a day.
fn minutes(text: &str) -> Result<Duration, Failure> {
    let minutes = text
        .parse()
        .ok()
        .filter(|minutes| (1..=1440).contains(minutes));
    let minutes = minutes.map(Duration::from_mins);
    minutes
        .ok_or_else(|| Failure::Usage(format!("{text} is not a number of minutes from 1 to 1440")))
}

pub fn reset_primary(arguments: &Parsed) -> Outcome {
    configuration::change(|settings| settings.for_now = None)?;
    show(Which::Primary, arguments)
}

pub fn begin_focus(arguments: &Parsed) -> Outcome {
    let target = browser(Which::Primary, arguments)?;
    let mode = match arguments.value("--mode") {
        Some(name) => Some(modes::find(&configuration::read()?, name)?),
        None if target.is_none() => return Err(no_browser()),
        None => None,
    };
    configuration::change(|settings| settings.begin_focus(target, mode))?;
    show(Which::Primary, arguments)
}

pub fn end_focus(arguments: &Parsed) -> Outcome {
    configuration::change(Settings::end_focus)?;
    show(Which::Primary, arguments)
}

/// The options that choose something else than one browser.
const OTHERS: [(&str, Option<Way>); 3] = [
    ("--prompt", None),
    ("--running", Some(Way::Running)),
    ("--last-used", Some(Way::LastUsed)),
];

fn no_browser() -> Failure {
    Failure::Usage("--app, --prompt, --running or --last-used is missing".to_owned())
}

/// The destination that the options name, if they name any.
fn browser(which: Which, arguments: &Parsed) -> Result<Option<Target>, Failure> {
    let named = named(arguments)?;
    let mut others = OTHERS.iter().filter(|(option, _)| arguments.has(option));
    let other = others.next();
    let second = others.next();
    if let Some((option, _)) = other
        && let Some(second) = second
            .map(|(option, _)| *option)
            .or(named.as_ref().map(|_| "--app"))
    {
        let why = format!("{option} and {second} exclude each other");
        return Err(Failure::Usage(why));
    }
    Ok(Some(match (named, other) {
        (None, None) => return Ok(None),
        (_, Some((_, None))) => Target::Prompt,
        (_, Some((_, Some(way)))) => {
            let settings = configuration::read()?;
            let now = settings.in_force(SystemTime::now(), &System::default());
            let (old, is_primary) = match which {
                Which::Primary => (now.primary, true),
                Which::Alternative => (Some(now.alternative), false),
            };
            way.after(old, is_primary, &[])
        }
        (Some(named), None) => {
            let settings = configuration::read()?;
            let (target, place) = named.find(&settings, &System::default(), platform()?)?;
            // An app such as a messenger opens only links of its own service.
            if let Target::App(_) = target {
                let why = format!("{} is not a browser", place.name());
                return Err(Failure::NotFound(why));
            }
            target
        }
    }))
}

fn show(which: Which, arguments: &Parsed) -> Outcome {
    let settings = configuration::read()?;
    let system = System::default();
    let at = SystemTime::now();
    let now = settings.in_force(at, &system);
    let for_now = settings.for_now(at);
    let target = match which {
        Which::Primary => now.primary,
        Which::Alternative => Some(now.alternative),
    };
    // A list that cannot be read makes every browser look gone, and then the
    // stored name has to do.
    let browsers = system.browsers().unwrap_or_default();
    let name_of = |target: &Target| match resolve(target, &browsers, |id| system.app(id)) {
        Ok(found) => found.destination.name(),
        Err(_) => target.label(),
    };
    let name = target.map(name_of);
    let problem = target.and_then(|target| usable(target, &browsers, |id| system.app(id)).err());
    let key = settings.held_key(platform()?);
    if arguments.has("--json") {
        let mut document = json!({
            "schema_version": SCHEMA_VERSION,
            "target": target,
            "name": name,
            "problem": problem,
        });
        if !settings.modes.is_empty() {
            document["mode"] = modes::entry(&now.mode);
        }
        match which {
            Which::Primary => {
                if settings.lent().is_some() {
                    document["focus"] = json!({ "before": now.own });
                }
                if let Some(for_now) = for_now {
                    document["until"] = json!(for_now.until);
                }
            }
            Which::Alternative => document["key"] = json!(key),
        }
        return Ok(pretty(&document));
    }
    let mut text = match (which, name) {
        (_, None) => {
            "No primary browser is chosen. The first browser of the list stands in for it."
                .to_owned()
        }
        (Which::Primary, Some(name)) => format!("Links without a rule open in {name}."),
        (Which::Alternative, Some(name)) => {
            format!("Links open in {name} while the key {} is held.", key.key())
        }
    };
    if let Some((_, several)) = target.and_then(Target::several) {
        let among: Vec<String> = match several.among.as_slice() {
            [] => vec!["every shown browser".to_owned()],
            among => among.iter().map(name_of).collect(),
        };
        text.push_str(&format!("\nIts browsers: {}.", among.join(", ")));
        let otherwise = match (&several.otherwise, which) {
            (Some(target), _) => name_of(target),
            (None, Which::Primary) => "the first shown browser".to_owned(),
            (None, Which::Alternative) => "the primary browser".to_owned(),
        };
        text.push_str(&format!("\nWhen none of them applies: {otherwise}."));
    }
    if matches!(which, Which::Primary) {
        if let Some(for_now) = for_now {
            let until = modes::moment(from_millis(for_now.until), at, &system);
            text.push_str(&format!("\nThis lasts until {until}."));
        } else if settings.lent().is_some() {
            text.push_str("\nThis lasts until the focus ends.");
        }
    }
    if !settings.modes.is_empty() {
        text.push('\n');
        text.push_str(&modes::sentence(&now.mode, at, &system));
    }
    if let Some(problem) = problem {
        text.push_str(&format!("\nIt cannot be used: {problem}."));
    }
    Ok(text)
}
