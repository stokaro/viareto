//! The path of a link from its arrival to the browser that opens it.
//!
//! [`Router::decide`] runs every stage in the order of
//! [`Stage::ORDER`](crate::event::Stage::ORDER) and opens nothing, so a dry
//! run and a click take the same way. [`Router::open`] hands the decisions to
//! the system. Two rules hold throughout: a link always opens somewhere, and
//! it opens once.

use serde::Serialize;

use crate::automation::{Context, RuleName};
use crate::browsers::{self as known, is_router};
use crate::choice::{self, Choice};
use crate::event::{EventKind, Listener, Reason, Stage, Trail};
use crate::feature::Platform;
use crate::held::{Held, Verdict};
use crate::link::Link;
use crate::links::{clean, expand, https, unwrap};
use crate::managed::Permission;
use crate::modes::InForce;
use crate::ports::{App, Availability, NotOpened, Place, Ports, Takes};
use crate::request::{Channel, Confidence, Keys, Request, RequestId, Source, sender};
use crate::rules::{About, Hit, Position, Rule, Rules, Subject};
use crate::script;
use crate::services::{Refused, Service};
use crate::settings::{Settings, Use};
use crate::target::{AppId, AutomationTarget, Browser, OpenOptions, Target, Workspaces};
use crate::{say, word};

/// Where a decided link goes.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "to", rename_all = "kebab-case")]
pub enum Destination {
    /// A browser or an app on this machine.
    Place {
        place: Place,
    },
    /// The app that handles the link's own scheme. Only a script or a desktop
    /// app's rule makes such a link.
    Handler,
    Automation {
        automation: AutomationTarget,
    },
    /// The picker asks.
    Prompt,
    /// A rule keeps the link from opening.
    Nothing,
    /// A rule puts the link on the clipboard.
    Copy,
    /// There is nowhere to open it.
    Nowhere {
        error: String,
    },
}

impl Destination {
    fn target(&self) -> Target {
        match self {
            Destination::Place { place } => place.target(),
            Destination::Automation { automation } => Target::Automation(automation.clone()),
            Destination::Nothing => Target::Nothing,
            Destination::Copy => Target::Copy,
            Destination::Handler | Destination::Prompt | Destination::Nowhere { .. } => {
                Target::Prompt
            }
        }
    }

    pub fn name(&self) -> String {
        match self {
            Destination::Place { place } => place.name(),
            Destination::Handler => say!("place-handler"),
            Destination::Automation { automation } => {
                say!("place-automation", name = &automation.run)
            }
            Destination::Prompt => say!("place-picker"),
            Destination::Nothing => say!("place-nothing"),
            Destination::Copy => say!("place-clipboard"),
            Destination::Nowhere { .. } => say!("place-nowhere"),
        }
    }
}

/// What happens to one link of a request.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Decision {
    #[serde(skip)]
    pub request: RequestId,
    /// The position of the link in its request, from zero.
    pub index: usize,
    /// The link as it arrived.
    pub arrived: Link,
    /// The link the destination gets.
    pub link: Link,
    #[serde(flatten)]
    pub destination: Destination,
    pub options: OpenOptions,
    pub reason: Reason,
    /// Why it is this one, when the destination of the settings names several
    /// browsers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picked: Option<Picked>,
    /// The browsers that the picker is about. Empty stands for all of them.
    #[serde(skip)]
    pub among: Vec<Choice>,
    /// What chose the destination. It stays when the link falls back.
    #[serde(skip)]
    by: Reason,
    /// What the user has to know: a profile that is gone, a destination that
    /// could not be used.
    pub notices: Vec<String>,
    /// The last thing that went wrong, without what happened instead.
    #[serde(skip)]
    problem: Option<String>,
    /// The last form of the link a browser can open. It differs from `link`
    /// when an app's own scheme or a script changed the scheme.
    #[serde(skip)]
    for_browser: Link,
    /// The one fallback a link gets is used up.
    #[serde(skip)]
    fell_back: bool,
    /// The app the link must not go back to.
    #[serde(skip)]
    source: Source,
    #[serde(skip)]
    channel: Channel,
    #[serde(skip)]
    keys: Availability<Keys>,
    /// The page that waits for the answer.
    #[serde(skip)]
    held: Option<Held>,
    /// The link as the user has written it in the picker.
    #[serde(skip)]
    edited: Option<Link>,
}

impl Decision {
    /// A link that waited for an answer when Viareto ended, or one that has
    /// opened. Everything that changes a link has been done already.
    pub(crate) fn asked_again(
        link: Link,
        arrived: Link,
        source: Source,
        reason: Reason,
    ) -> Decision {
        Decision {
            request: RequestId::next(),
            index: 0,
            arrived,
            for_browser: link.clone(),
            link,
            destination: Destination::Prompt,
            options: OpenOptions::default(),
            by: reason.clone(),
            reason,
            picked: None,
            among: Vec::new(),
            notices: Vec::new(),
            problem: None,
            fell_back: false,
            source,
            channel: Channel::Click,
            keys: Availability::unavailable(word!("route-old")),
            held: None,
            edited: None,
        }
    }

    /// Opens this link in place of the one that the picker asked about.
    pub fn edit(&mut self, link: Link) {
        self.edited = Some(link).filter(|link| *link != self.link);
    }

    /// The link that an answer opens.
    pub fn wanted(&self) -> &Link {
        self.edited.as_ref().unwrap_or(&self.link)
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Why the link goes there, in the words after "because".
    pub fn because(&self) -> String {
        because(&self.reason, self.picked.as_ref())
    }

    /// The user chose another place, or the link fell back to one.
    fn redirect(&mut self, destination: Destination, reason: Reason) {
        self.destination = destination;
        self.reason = reason;
        self.picked = None;
        self.among = Vec::new();
    }

    fn closed(self, deed: Deed) -> Closed {
        Closed {
            deed,
            arrived: self.arrived,
            link: self.for_browser,
            source: self.source,
            by: self.by,
        }
    }

    /// What an automation gets to know.
    fn context(&self) -> Context {
        Context {
            link: self.link.clone(),
            arrived: self.arrived.clone(),
            channel: self.channel,
            source: self.source.app().cloned(),
            keys: match &self.keys {
                Availability::Available(keys) => Some(keys.iter().collect()),
                Availability::Unavailable(_) => None,
            },
            rule: match &self.reason {
                Reason::Rule { id, name } => Some(RuleName {
                    id: id.clone(),
                    name: name.clone(),
                }),
                _ => None,
            },
            background: self.options.background,
        }
    }
}

/// Links that wait for the user's choice in one picker.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub decisions: Vec<Decision>,
    pub choices: Vec<Choice>,
}

impl Question {
    /// Gives the links back to the pages that hold them, because nobody can be
    /// asked.
    pub fn stay(self) {
        for decision in self.decisions {
            if let Some(held) = &decision.held {
                held.say(Verdict::Stay(decision.for_browser));
            }
        }
    }
}

/// A link that has opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    /// The link as it arrived.
    pub arrived: Link,
    /// The last form of it that a browser can open. An app may have got one
    /// with its own scheme.
    pub link: Link,
    /// `None` for the app that takes the link's own scheme.
    pub target: Option<Target>,
    /// The name of the place.
    pub name: String,
    pub source: Source,
    /// What chose the place, or the one that could not be used.
    pub by: Reason,
    /// As in [`Decision`].
    pub picked: Option<Picked>,
    /// What went wrong on the way.
    pub problem: Option<String>,
}

/// What a rule did with a link in place of opening it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Deed {
    Dropped,
    Copied,
}

/// A link that a rule has kept from opening.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub deed: Deed,
    /// As in [`Opened`].
    pub arrived: Link,
    pub link: Link,
    pub source: Source,
    pub by: Reason,
}

/// A link that has not opened anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    /// As in [`Opened`].
    pub arrived: Link,
    pub link: Link,
    pub source: Source,
    pub by: Reason,
    pub error: String,
}

/// What came of opening a request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub opened: Vec<Opened>,
    /// What rules have kept from opening.
    pub closed: Vec<Closed>,
    pub lost: Vec<Lost>,
    /// The picker to show.
    pub question: Option<Question>,
    /// Messages for the user, each once.
    pub notices: Vec<String>,
}

impl Report {
    fn notice(&mut self, text: String) {
        if !self.notices.contains(&text) {
            self.notices.push(text);
        }
    }
}

/// Decides where links go and opens them.
#[derive(Clone, Copy)]
pub struct Router<'a> {
    pub settings: &'a Settings,
    /// What counts of the settings now, from [`Settings::in_force`].
    pub now: &'a InForce<'a>,
    /// The compiled `settings.rules`.
    pub rules: &'a Rules,
    pub ports: Ports<'a>,
    pub platform: Platform,
    /// Gets the events. `None` while no log is open.
    pub listener: Option<&'a dyn Listener>,
}

/// A target that was found, and what was lost on the way.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub destination: Destination,
    pub notice: Option<String>,
    /// Why it is this one of several browsers.
    pub picked: Option<Picked>,
    /// The browsers that the picker is about. Empty stands for all of them.
    pub among: Vec<Choice>,
}

impl Resolved {
    fn plain(destination: Destination) -> Resolved {
        Resolved {
            destination,
            notice: None,
            picked: None,
            among: Vec::new(),
        }
    }
}

/// The sentence for a target that [`resolve`] refuses.
pub fn unusable(target: &Target, why: &str) -> String {
    let name = match target.several() {
        // The label is no name but a few words.
        Some((way, _)) => way.title().to_owned(),
        None => target.label(),
    };
    say!("route-unusable", name = name, why = why)
}

/// Finds a target on this machine, or says why no link can go there. `app`
/// finds an app that is not in the list of browsers. A target with several
/// browsers needs the router, see [`usable`].
pub fn resolve(
    target: &Target,
    browsers: &[Browser],
    app: impl FnOnce(&AppId) -> Option<App>,
) -> Result<Resolved, String> {
    let find = |id: &AppId| known::find(browsers, id).map(|(browser, _)| browser);
    let found = |destination| Ok(Resolved::plain(destination));
    let missing = || Err(say!("route-missing"));
    match target {
        Target::Browser(target) => {
            let Some((browser, is_exact)) = known::find(browsers, &target.browser) else {
                return missing();
            };
            // The profile of another system says nothing here.
            if target.profile.is_some() && !is_exact {
                return missing();
            }
            let mut profile = target.profile.clone();
            let mut notice = None;
            if let Some(id) = &profile
                && !browser.takes_profile(id)
            {
                let name = target.label.as_deref().unwrap_or(id.as_str());
                notice = Some(match id.container() {
                    Some(_) => say!("route-no-container", name = name, browser = &browser.name),
                    None => say!("route-no-profile", name = name, browser = &browser.name),
                });
                // The profile around a container can still be there.
                profile = browser.without_container(id);
            }
            Ok(Resolved {
                notice,
                ..Resolved::plain(Destination::Place {
                    place: Place::Browser {
                        browser: browser.clone(),
                        profile,
                    },
                })
            })
        }
        Target::Private(target) => match find(&target.app) {
            Some(browser) if browser.capabilities.private_window => found(Destination::Place {
                place: Place::Private {
                    browser: browser.clone(),
                },
            }),
            Some(_) => Err(say!("route-no-private")),
            None => missing(),
        },
        Target::App(target) => {
            if let Some(browser) = find(&target.app) {
                return found(Destination::Place {
                    place: Place::Browser {
                        browser: browser.clone(),
                        profile: None,
                    },
                });
            }
            if is_router(&target.app) {
                return Err(say!("route-loop"));
            }
            let Some(app) = app(&target.app) else {
                return missing();
            };
            let workspace = match (&target.workspace, &app.workspaces) {
                (None, _) => None,
                (Some(_), Workspaces::Unknown(why)) => {
                    return Err(Refused::Unknown(*why).to_string());
                }
                (Some(id), known) => match known.find(id) {
                    Some(workspace) => Some(workspace.clone()),
                    None => return Err(say!("route-workspace")),
                },
            };
            found(Destination::Place {
                place: Place::App { app, workspace },
            })
        }
        Target::Prompt => found(Destination::Prompt),
        // Everything else has to open a link, whatever a file says.
        Target::Nothing | Target::Copy => Err(say!("route-rule-only")),
        Target::Absent => Err(say!("route-absent")),
        Target::Automation(automation) if automation.run.trim().is_empty() => {
            Err(say!("route-no-name"))
        }
        Target::Automation(automation) if !automation.confirmed => Err(say!("route-unconfirmed")),
        Target::Automation(automation) => found(Destination::Automation {
            automation: automation.clone(),
        }),
        Target::Running(_) | Target::LastUsed(_) | Target::Shortlist(_) => {
            Err(say!("route-depends"))
        }
        Target::Unknown(_) => Err(say!("route-newer")),
    }
}

/// A request with what the system says at the moment when it arrives.
struct Arrival<'a> {
    request: &'a Request,
    /// Of the window that the links come from.
    title: Availability<String>,
    browsers: Vec<Browser>,
}

/// Where a link goes before the last checks.
struct Choosing {
    destination: Destination,
    /// The link for the service's own app.
    link: Option<Link>,
    options: OpenOptions,
    reason: Reason,
    by: Reason,
    picked: Option<Picked>,
    among: Vec<Choice>,
    notices: Vec<String>,
    problem: Option<String>,
    fell_back: bool,
    script: Option<String>,
    by_rule: bool,
}

impl Router<'_> {
    /// Runs every stage but the last for each link of a request.
    pub fn decide(&self, request: &Request) -> Vec<Decision> {
        self.plan(request).0
    }

    /// Keep the browser list for a picker that follows immediately. A later
    /// answer still checks that the chosen browser and profile are there.
    fn plan(&self, request: &Request) -> (Vec<Decision>, Vec<Browser>) {
        // The first of all, because another window can come to the front.
        let title = self.title(request);
        // An empty list is handled below like a machine without a browser.
        let browsers = self.ports.catalog.browsers();
        let error = browsers.as_ref().err().map(ToString::to_string);
        let arrival = Arrival {
            request,
            title,
            browsers: browsers.unwrap_or_default(),
        };
        let decisions = request
            .links
            .iter()
            .enumerate()
            .map(|(index, link)| {
                let trail = self.trail(request.id, index);
                trail.report(|| EventKind::Received {
                    link: link.clone(),
                    channel: request.channel,
                    source: request.source.clone(),
                });
                if !self.settings.modes.is_empty() {
                    trail.report(|| EventKind::InMode {
                        name: self.now.mode.name.clone(),
                        why: self.now.mode.why,
                    });
                }
                if let Some(error) = &error {
                    trail.report(|| EventKind::TargetFailed {
                        name: say!("route-browser-list"),
                        error: error.clone(),
                    });
                }
                self.decide_one(&arrival, index, link, trail)
            })
            .collect();
        (decisions, arrival.browsers)
    }

    /// Reads the title of the window that the links come from, if a rule looks
    /// at it.
    fn title(&self, request: &Request) -> Availability<String> {
        if !self.rules.look_at(About::Title) {
            return Availability::unavailable(word!("route-no-rule"));
        }
        let title = self.ports.titles.title(&request.source);
        if let Availability::Unavailable(why) = &title {
            self.trail(request.id, 0)
                .report(|| EventKind::OptionDropped {
                    option: word!("option-title"),
                    why: why.to_string(),
                });
        }
        title
    }

    /// Decides and opens.
    pub fn route(&self, request: &Request) -> Report {
        let (decisions, browsers) = self.plan(request);
        self.open_with(decisions, browsers)
    }

    fn trail(&self, request: RequestId, index: usize) -> Trail<'_> {
        Trail {
            listener: self.listener,
            clock: self.ports.clock,
            request,
            index,
        }
    }

    fn decide_one(
        &self,
        arrival: &Arrival<'_>,
        index: usize,
        arrived: &Link,
        trail: Trail<'_>,
    ) -> Decision {
        let request = arrival.request;
        let mut link = arrived.clone();
        let mut protected = false;
        if link.is_web() {
            protected = self.unwrap_and_expand(&mut link, trail);
            self.clean(&mut link, trail);
        }
        if self.settings.links.run_script && !link.is_own() {
            self.script(
                &mut link,
                &self.settings.links.script,
                Stage::Script,
                request,
                trail,
            );
        }

        let mut chosen = self.choose(arrival, arrived, &link, protected, trail);
        // The app of a service gets the link that it understands, whoever
        // chose the app.
        if chosen.link.is_none()
            && !protected
            && let Some(Ok(converted)) = self.for_app(&chosen.destination, &link)
        {
            chosen.link = Some(converted);
        }
        // A link with an app's own scheme is of no use to a browser, so the
        // fallback gets the one before it.
        let mut before_app = None;
        if let Some(converted) = chosen.link.take() {
            changed(trail, Stage::Rules, &link, &converted, || {
                say!("route-for", destination = chosen.destination.name())
            });
            before_app = Some(std::mem::replace(&mut link, converted));
        }
        if let Some(script) = chosen.script.take() {
            self.script(&mut link, &script, Stage::RuleScript, request, trail);
        }
        if self.settings.links.https
            && !chosen.by_rule
            && let Some(upgraded) = https::upgrade(&link)
        {
            changed(trail, Stage::Https, &link, &upgraded, String::new);
            link = upgraded;
        }
        if protected {
            // The destination gets the wrapped link, so that the service
            // which wrapped it still checks it.
            trail.report(|| EventKind::KeptProtected {
                link: arrived.clone(),
            });
            link = arrived.clone();
        }

        let opens_in_browser = link.is_web() || link.is_file();
        let for_browser = match before_app {
            Some(link) => link,
            None if opens_in_browser => link.clone(),
            None => arrived.clone(),
        };
        if link.is_own() {
            chosen.destination = Destination::Nowhere {
                error: say!("route-command"),
            };
        } else if !opens_in_browser
            && !matches!(
                chosen.destination,
                Destination::Place {
                    place: Place::App { .. }
                } | Destination::Automation { .. }
                    | Destination::Nothing
                    | Destination::Copy
                    | Destination::Nowhere { .. }
            )
        {
            chosen.destination = Destination::Handler;
        }
        self.settle_options(&chosen.destination, &mut chosen.options, trail);
        trail.report(|| EventKind::Decided {
            link: link.clone(),
            to: chosen.destination.target(),
            name: chosen.destination.name(),
            options: chosen.options.clone(),
            reason: chosen.reason.clone(),
        });
        Decision {
            request: request.id,
            index,
            arrived: arrived.clone(),
            link,
            destination: chosen.destination,
            options: chosen.options,
            reason: chosen.reason,
            picked: chosen.picked,
            among: chosen.among,
            by: chosen.by,
            notices: chosen.notices,
            problem: chosen.problem,
            for_browser,
            fell_back: chosen.fell_back,
            source: request.source.clone(),
            channel: request.channel,
            keys: request.keys.clone(),
            held: request.held.clone(),
            edited: None,
        }
    }

    /// Returns whether the browser has to get the link as it arrived.
    fn unwrap_and_expand(&self, link: &mut Link, trail: Trail<'_>) -> bool {
        let options = &self.settings.links;
        let mut unwrapped = options.unwrap && unwrap_stage(link, trail);
        if options.expand {
            let more = match expand::parse_hosts(&options.expand_hosts) {
                Ok(hosts) => hosts,
                Err(lines) => {
                    trail.report(|| EventKind::StageFailed {
                        stage: Stage::Expand,
                        error: say!("route-host-lines", count = lines.len()),
                    });
                    options
                        .expand_hosts
                        .iter()
                        .filter_map(|line| expand::ShortHost::parse(line))
                        .collect()
                }
            };
            let expansion = expand::expand(link, &more, self.ports.network);
            let expanded = !expansion.steps.is_empty();
            for step in expansion.steps {
                changed(trail, Stage::Expand, &step.from, &step.to, || {
                    say!("route-network", host = step.from.host().unwrap_or_default())
                });
                *link = step.to;
            }
            if let Some(error) = expansion.error {
                trail.report(|| EventKind::StageFailed {
                    stage: Stage::Expand,
                    error,
                });
            }
            // A short link may lead to a wrapped one.
            if expanded && options.unwrap {
                unwrapped |= unwrap_stage(link, trail);
            }
        }
        unwrapped && options.open_protected
    }

    fn clean(&self, link: &mut Link, trail: Trail<'_>) {
        if self.settings.links.clean
            && let Some(cleaned) = clean::clean(link)
        {
            changed(trail, Stage::Clean, link, &cleaned.link, || {
                cleaned.removed.join(word!("list-comma"))
            });
            *link = cleaned.link;
        }
    }

    fn script(
        &self,
        link: &mut Link,
        script: &str,
        stage: Stage,
        request: &Request,
        trail: Trail<'_>,
    ) {
        if script.trim().is_empty() {
            return;
        }
        let ran = script::run(self.ports, script, link, request.source.app());
        for line in ran.console {
            trail.report(|| EventKind::Console { stage, line });
        }
        match ran.link {
            Ok(after) => {
                if after != *link {
                    changed(trail, stage, link, &after, String::new);
                    *link = after;
                }
            }
            Err(error) => trail.report(|| EventKind::StageFailed { stage, error }),
        }
    }

    /// Why the user cannot have something.
    fn not_allowed(&self) -> String {
        let by = self
            .settings
            .managed_by()
            .unwrap_or(word!("route-organization"));
        say!("route-managed", by = by)
    }

    /// Finds the destination: what the sender asked for, the alternative
    /// browser while its key is held, a rule, or the primary browser.
    fn choose(
        &self,
        arrival: &Arrival<'_>,
        arrived: &Link,
        link: &Link,
        protected: bool,
        trail: Trail<'_>,
    ) -> Choosing {
        let request = arrival.request;
        let options = OpenOptions {
            background: request.force.background,
            ..OpenOptions::default()
        };
        if arrived.is_own() {
            return Choosing::plain(Destination::Prompt, options, Reason::Requested);
        }
        if let Some(target) = &request.force.target {
            return self.settle(target, link, options, Reason::Requested, arrival, trail);
        }
        if request.force.prompt {
            let prompt = &Target::Prompt;
            return self.settle(prompt, link, options, Reason::Requested, arrival, trail);
        }
        let key = self.settings.held_key(self.platform);
        let is_held = match &request.keys {
            Availability::Available(keys) => keys.contains(key),
            Availability::Unavailable(why) => {
                trail.report(|| EventKind::OptionDropped {
                    option: word!("option-alternative"),
                    why: why.to_string(),
                });
                false
            }
        };
        // The key means the opposite of the option for the extension. The
        // picker has the alternative browser too.
        let special = if request.channel == Channel::Extension {
            (is_held != self.settings.picker.for_extension)
                .then_some((&Target::Prompt, Reason::Extension))
        } else {
            is_held.then_some((self.now.alternative, Reason::Alternative { key }))
        };
        if let Some((target, reason)) = special {
            return self.settle(target, link, options, reason, arrival, trail);
        }
        let subject = Subject::new(link, &request.source, request.channel)
            .in_mode(&self.now.mode.id)
            .with_keys(request.keys.clone())
            .with_title(arrival.title.clone());
        for position in [Position::BeforeApps, Position::AfterApps] {
            for (rule, hit) in self.rules.matching(&subject, position) {
                let resolved = self.resolve_with(&rule.target, link, arrival);
                if let Ok(resolved) = &resolved
                    && returns(
                        &resolved.destination,
                        sender(&request.source, request.held.as_ref()),
                    )
                {
                    trail.report(|| EventKind::RuleSkipped {
                        id: rule.id.clone(),
                        name: rule.name.clone(),
                        why: say!("route-own-link"),
                    });
                    continue;
                }
                trail.report(|| EventKind::RuleMatched {
                    id: rule.id.clone(),
                    name: rule.name.clone(),
                    managed_by: self
                        .settings
                        .managed_by()
                        .filter(|_| rule.managed)
                        .map(str::to_owned),
                    value: matched_value(rule, &hit),
                });
                let mut options = OpenOptions {
                    background: options.background || rule.background,
                    ..rule.options()
                };
                let is_allowed = |permission| rule.managed || self.settings.allows(permission);
                if !options.arguments.is_empty() && !is_allowed(Permission::LaunchArguments) {
                    options.arguments.clear();
                    trail.report(|| EventKind::OptionDropped {
                        option: word!("option-arguments"),
                        why: self.not_allowed(),
                    });
                }
                if rule.launch.waits_for_consent() {
                    trail.report(|| EventKind::OptionDropped {
                        option: word!("option-arguments"),
                        why: say!("route-no-arguments"),
                    });
                }
                let reason = Reason::Rule {
                    id: rule.id.clone(),
                    name: rule.name.clone(),
                };
                let target = &rule.target;
                let resolved = match target {
                    Target::Nothing => Ok(Resolved::plain(Destination::Nothing)),
                    Target::Copy => Ok(Resolved::plain(Destination::Copy)),
                    Target::Automation(_) if !is_allowed(Permission::Automations) => {
                        Err(self.not_allowed())
                    }
                    _ => resolved,
                };
                let mut chosen = self.settle_as(target, resolved, options, reason, arrival, trail);
                if is_allowed(Permission::Scripts) {
                    chosen.script.clone_from(&rule.script);
                } else if rule.script.is_some() {
                    trail.report(|| EventKind::OptionDropped {
                        option: word!("option-script"),
                        why: self.not_allowed(),
                    });
                }
                chosen.by_rule = true;
                return chosen;
            }
            if position == Position::BeforeApps
                && let Some(chosen) = self.service(arrival, link, protected, options.clone(), trail)
            {
                return chosen;
            }
        }
        match self.now.primary {
            Some(primary) => self.settle(primary, link, options, Reason::Primary, arrival, trail),
            None => match self.first_browser(
                &arrival.browsers,
                sender(&request.source, request.held.as_ref()),
                None,
            ) {
                Some(place) => {
                    Choosing::plain(Destination::Place { place }, options, Reason::Primary)
                }
                None => Choosing::plain(nowhere(), options, Reason::Primary),
            },
        }
    }

    /// The built-in rules: a link of a service opens in its app, or where the
    /// user sends the service.
    fn service(
        &self,
        arrival: &Arrival<'_>,
        link: &Link,
        protected: bool,
        options: OpenOptions,
        trail: Trail<'_>,
    ) -> Option<Choosing> {
        let request = arrival.request;
        for service in Service::of(link) {
            let skip = |why: &str| {
                trail.report(|| EventKind::ServiceSkipped {
                    key: service.key.to_owned(),
                    name: service.name.to_owned(),
                    why: why.to_owned(),
                });
            };
            let chosen = self.settings.apps.get(service.key);
            let own = service.apps(self.platform, self.ports.catalog);
            let target = match chosen.unwrap_or(&Use::App) {
                Use::Off => {
                    skip(word!("route-off"));
                    continue;
                }
                Use::App => match own.first() {
                    Some(app) => Target::app(app.id.clone()),
                    None => {
                        if service.has_app(self.platform) {
                            skip(word!("route-missing"));
                        }
                        continue;
                    }
                },
                Use::Target(target) => target.clone(),
            };
            let resolved = self.resolve(&target, arrival);
            let destination = resolved
                .as_ref()
                .ok()
                .map(|found| found.destination.clone());
            if let Some(destination) = &destination
                && returns(destination, sender(&request.source, request.held.as_ref()))
            {
                skip(word!("route-from-there"));
                continue;
            }
            let mut converted = None;
            if let Some(Destination::Place {
                place: Place::App { app, workspace },
            }) = &destination
            {
                if protected {
                    skip(word!("route-unchanged"));
                    continue;
                }
                // Any other app gets the web link.
                if own.iter().any(|own| own.id == app.id) {
                    match service.own_link(link, &app.workspaces, workspace.as_ref()) {
                        Ok(own) => converted = Some(own),
                        Err(why) => {
                            skip(&why.to_string());
                            continue;
                        }
                    }
                }
            }
            trail.report(|| EventKind::ServiceMatched {
                key: service.key.to_owned(),
                name: service.name.to_owned(),
            });
            let reason = Reason::Service {
                key: service.key.to_owned(),
                name: service.name.to_owned(),
            };
            let mut chosen = self.settle_as(&target, resolved, options, reason, arrival, trail);
            chosen.link = converted;
            chosen.by_rule = true;
            return Some(chosen);
        }
        None
    }

    /// Turns a target into a destination that exists here, or into the
    /// fallback with the reason.
    fn settle(
        &self,
        target: &Target,
        link: &Link,
        options: OpenOptions,
        reason: Reason,
        arrival: &Arrival<'_>,
        trail: Trail<'_>,
    ) -> Choosing {
        let resolved = self.resolve_with(target, link, arrival);
        self.settle_as(target, resolved, options, reason, arrival, trail)
    }

    /// The same for a target that has been looked for.
    fn settle_as(
        &self,
        target: &Target,
        resolved: Result<Resolved, String>,
        options: OpenOptions,
        reason: Reason,
        arrival: &Arrival<'_>,
        trail: Trail<'_>,
    ) -> Choosing {
        let Arrival {
            request, browsers, ..
        } = arrival;
        if let Ok(Resolved {
            picked: Some(picked),
            destination,
            ..
        }) = &resolved
        {
            trail.report(|| EventKind::Picked {
                from: target.label(),
                name: destination.name(),
                why: picked.clone(),
            });
        }
        let error = match resolved {
            Ok(resolved)
                if returns(
                    &resolved.destination,
                    sender(&request.source, request.held.as_ref()),
                ) && !is_requested_browser(&reason, &resolved.destination) =>
            {
                let name = resolved.destination.name();
                let error = say!("route-from", name = &name);
                trail.report(|| EventKind::TargetFailed {
                    name: name.clone(),
                    error: error.clone(),
                });
                // Asking is better than a guess: the user just sent the link
                // away from this browser.
                let reason = Reason::Fallback { from: name, error };
                return self.prompt(options, reason, arrival, trail);
            }
            Ok(Resolved {
                destination: Destination::Prompt,
                picked,
                among,
                ..
            }) => {
                let mut chosen = self.prompt(options, reason, arrival, trail);
                if chosen.destination == Destination::Prompt {
                    (chosen.picked, chosen.among) = (picked, among);
                }
                return chosen;
            }
            Ok(resolved) => {
                let mut chosen = Choosing::plain(resolved.destination, options, reason);
                chosen.picked = resolved.picked;
                if let Some(notice) = resolved.notice {
                    trail.report(|| EventKind::OptionDropped {
                        option: word!("option-profile"),
                        why: notice.clone(),
                    });
                    chosen.problem = Some(notice.clone());
                    chosen.notices.push(notice);
                }
                return chosen;
            }
            Err(error) => error,
        };
        let name = target.label();
        trail.report(|| EventKind::TargetFailed {
            name: name.clone(),
            error: error.clone(),
        });
        let destination = match self.fallback(
            browsers,
            sender(&request.source, request.held.as_ref()),
            None,
        ) {
            Some(place) => Destination::Place { place },
            None => nowhere(),
        };
        let problem = failure(&name, &error);
        let notice = and_instead(&problem, &destination);
        let mut chosen = Choosing::plain(
            destination,
            OpenOptions {
                background: options.background,
                ..OpenOptions::default()
            },
            Reason::Fallback { from: name, error },
        );
        chosen.by = reason;
        chosen.problem = Some(problem);
        chosen.fell_back = true;
        chosen.notices.push(notice);
        chosen
    }

    /// The picker, or a browser when nobody can answer it.
    fn prompt(
        &self,
        options: OpenOptions,
        reason: Reason,
        arrival: &Arrival<'_>,
        trail: Trail<'_>,
    ) -> Choosing {
        let Arrival {
            request, browsers, ..
        } = arrival;
        if browsers.is_empty() {
            return Choosing::plain(nowhere(), options, reason);
        }
        if self.settings.picker.skip_when_locked {
            match self.ports.session.is_locked() {
                Availability::Available(true) => {
                    if let Some(place) = self.fallback(
                        browsers,
                        sender(&request.source, request.held.as_ref()),
                        None,
                    ) {
                        let instead = Reason::Fallback {
                            from: Destination::Prompt.name(),
                            error: say!("route-locked"),
                        };
                        let place = Destination::Place { place };
                        // The user wants it like this, so nothing went wrong.
                        let mut chosen = Choosing::plain(place, options, instead);
                        chosen.by = reason;
                        return chosen;
                    }
                }
                Availability::Available(false) => {}
                Availability::Unavailable(why) => trail.report(|| EventKind::OptionDropped {
                    option: word!("option-skip-locked"),
                    why: why.to_string(),
                }),
            }
        }
        Choosing::plain(Destination::Prompt, options, reason)
    }

    /// The link that an app gets when it is the one of a service, or why it
    /// takes none of its own. `None` for every other destination.
    fn for_app(&self, destination: &Destination, link: &Link) -> Option<Result<Link, Refused>> {
        let Destination::Place {
            place: Place::App { app, workspace },
        } = destination
        else {
            return None;
        };
        let is_own = |service: &&Service| {
            let apps = service.apps(self.platform, self.ports.catalog);
            apps.iter().any(|own| own.id == app.id)
        };
        let service = Service::of(link).find(is_own);
        match (service, workspace) {
            (Some(service), only) => Some(service.own_link(link, &app.workspaces, only.as_ref())),
            (None, Some(_)) => Some(Err(Refused::OtherWorkspace)),
            (None, None) => None,
        }
    }

    /// Finds the target for a link. A workspace takes its own links only, and
    /// everything else would be lost there.
    fn resolve_with(
        &self,
        target: &Target,
        link: &Link,
        arrival: &Arrival<'_>,
    ) -> Result<Resolved, String> {
        let resolved = self.resolve(target, arrival)?;
        self.fits(&resolved.destination, link)?;
        Ok(resolved)
    }

    fn fits(&self, destination: &Destination, link: &Link) -> Result<(), String> {
        let is_one = matches!(
            destination,
            Destination::Place {
                place: Place::App {
                    workspace: Some(_),
                    ..
                }
            }
        );
        match self.for_app(destination, link) {
            Some(Err(why)) if is_one => Err(why.to_string()),
            _ => Ok(()),
        }
    }

    /// Finds the target for these links.
    fn resolve(&self, target: &Target, arrival: &Arrival<'_>) -> Result<Resolved, String> {
        let request = arrival.request;
        let sender = sender(&request.source, request.held.as_ref());
        self.resolve_for(target, &arrival.browsers, Some(sender))
    }

    fn resolve_for(
        &self,
        target: &Target,
        browsers: &[Browser],
        source: Option<&Source>,
    ) -> Result<Resolved, String> {
        match target.several() {
            Some((way, several)) => self.pick(way, several, browsers, source),
            None => resolve(target, browsers, |id| self.ports.catalog.app(id)),
        }
    }

    /// The primary browser if it can be used, or the first shown browser.
    fn fallback(
        &self,
        browsers: &[Browser],
        source: &Source,
        failed: Option<&Place>,
    ) -> Option<Place> {
        let primary = self
            .now
            .primary
            .and_then(|primary| self.resolve_for(primary, browsers, Some(source)).ok());
        if let Some(Resolved {
            destination: Destination::Place { place },
            ..
        }) = primary
            && Some(&place) != failed
            && !is_source(&place, source)
        {
            return Some(place);
        }
        self.first_browser(browsers, source, failed)
    }

    /// The first shown browser that did not fail and did not send the link.
    /// When only its sender is left, the link goes back there: a browser
    /// opens a link itself, so nothing loops, and the link is not lost.
    fn first_browser(
        &self,
        browsers: &[Browser],
        source: &Source,
        failed: Option<&Place>,
    ) -> Option<Place> {
        let shown = choice::shown(self.settings, browsers);
        let mut usable: Vec<Place> = shown
            .into_iter()
            .map(|choice| choice.place)
            .filter(|place| failed.is_none_or(|failed| failed.app_id() != place.app_id()))
            .collect();
        let at = usable
            .iter()
            .position(|place| !is_source(place, source))
            .unwrap_or(0);
        (at < usable.len()).then(|| usable.swap_remove(at))
    }

    /// Takes away what the destination cannot do, and says so. Adds the
    /// arguments of the browser itself.
    fn settle_options(
        &self,
        destination: &Destination,
        options: &mut OpenOptions,
        trail: Trail<'_>,
    ) {
        let takes = match destination {
            Destination::Place { place } => place.takes(),
            Destination::Automation { .. } => Takes {
                background: true,
                ..Takes::default()
            },
            Destination::Handler => Takes::default(),
            // Nothing opens, so nobody misses them.
            Destination::Nothing | Destination::Copy => {
                *options = OpenOptions::default();
                return;
            }
            // The choice in the picker decides later.
            Destination::Prompt | Destination::Nowhere { .. } => return,
        };
        let name = destination.name();
        let check = |option: &mut bool, can: bool, label: &'static str| {
            if *option && !can {
                *option = false;
                trail.report(|| EventKind::OptionDropped {
                    option: label,
                    why: say!("route-unsupported", name = &name),
                });
            }
        };
        check(
            &mut options.background,
            takes.background,
            word!("option-background"),
        );
        check(
            &mut options.new_window,
            takes.new_window,
            word!("option-new-window"),
        );
        check(
            &mut options.app_window,
            takes.app_window,
            word!("option-app-window"),
        );
        let mut has_arguments = !options.arguments.is_empty();
        check(
            &mut has_arguments,
            takes.arguments,
            word!("option-arguments"),
        );
        if !has_arguments {
            options.arguments = Vec::new();
        }
        if let Destination::Place { place } = destination {
            options
                .arguments
                .splice(..0, self.settings.arguments_of(place));
        }
    }

    /// Starts the primary browser without a link. While that is the picker or
    /// is gone, the first shown browser stands in for it.
    pub fn start(&self) -> Result<Place, String> {
        let browsers = self.ports.catalog.browsers();
        let browsers =
            browsers.map_err(|error| say!("route-list-error", error = error.to_string()))?;
        let unknown = Source::Unknown(say!("route-nobody"));
        let place = self
            .fallback(&browsers, &unknown, None)
            .ok_or(word!("route-no-browser"))?;
        self.start_in(place)
    }

    /// What a destination of the settings stands for now, without a link.
    pub fn destination(&self, target: &Target) -> Result<Destination, String> {
        let browsers = self.ports.catalog.browsers();
        let browsers =
            browsers.map_err(|error| say!("route-list-error", error = error.to_string()))?;
        let resolved = self.resolve_for(target, &browsers, None);
        Ok(resolved
            .map_err(|why| say!("log-reason", name = target.label(), why = why))?
            .destination)
    }

    /// Starts a browser, a profile, a private window or an app without a link.
    pub fn start_in(&self, place: Place) -> Result<Place, String> {
        let options = OpenOptions {
            arguments: self.settings.arguments_of(&place),
            ..OpenOptions::default()
        };
        match self.ports.launcher.open(&place, &[], &options) {
            Ok(()) => Ok(place),
            Err(failure) => Err(say!(
                "route-no-start",
                name = place.name(),
                error = failure.error.to_string()
            )),
        }
    }

    /// Opens decided links. Links for the same place open in one launch.
    /// Links for the picker come back as one question.
    pub fn open(&self, decisions: Vec<Decision>) -> Report {
        self.open_with(decisions, Vec::new())
    }

    fn open_with(&self, decisions: Vec<Decision>, browsers: Vec<Browser>) -> Report {
        let mut report = Report::default();
        let mut groups: Vec<Vec<Decision>> = Vec::new();
        let mut asked = Vec::new();
        for mut decision in decisions {
            for notice in std::mem::take(&mut decision.notices) {
                report.notice(notice);
            }
            if decision.destination == Destination::Prompt {
                self.trail(decision.request, decision.index)
                    .report(|| EventKind::Asked);
                asked.push(decision);
                continue;
            }
            let group = groups.iter_mut().find(|group| {
                group[0].destination == decision.destination
                    && group[0].options == decision.options
                    && !matches!(
                        decision.destination,
                        Destination::Handler | Destination::Automation { .. }
                    )
            });
            match group {
                Some(group) => group.push(decision),
                None => groups.push(vec![decision]),
            }
        }
        // A launch or automation can take time and change the list.
        let reuse_browsers = groups.is_empty() && !browsers.is_empty();
        // The other links do not wait for an automation.
        groups.sort_by_key(|group| matches!(group[0].destination, Destination::Automation { .. }));
        for group in groups {
            self.open_group(group, &mut report);
        }
        if !asked.is_empty() {
            let browsers = if reuse_browsers {
                browsers
            } else {
                self.ports.catalog.browsers().unwrap_or_default()
            };
            let choices = self.picker_choices(&browsers);
            report.question = Some(Question {
                decisions: asked,
                choices,
            });
        }
        report
    }

    /// Opens the links of a question where the user chose.
    pub fn answer(&self, question: Question, chosen: &Target, mut options: OpenOptions) -> Report {
        let browsers = self.ports.catalog.browsers().unwrap_or_default();
        let resolved = self.resolve_for(chosen, &browsers, None);
        let decisions = question
            .decisions
            .into_iter()
            .map(|mut decision| {
                let trail = self.trail(decision.request, decision.index);
                options.background |= decision.options.background;
                if let Some(after) = decision.edited.take() {
                    let before = std::mem::replace(&mut decision.link, after.clone());
                    decision.for_browser = after.clone();
                    trail.report(|| EventKind::Changed {
                        stage: Stage::Edit,
                        before,
                        after,
                        how: String::new(),
                    });
                }
                let resolved = resolved.clone().and_then(|resolved| {
                    self.fits(&resolved.destination, &decision.link)?;
                    Ok(resolved)
                });
                if let Ok(resolved) = &resolved
                    && let Some(Ok(converted)) = self.for_app(&resolved.destination, &decision.link)
                {
                    decision.link = converted;
                }
                match &resolved {
                    Ok(resolved) if resolved.destination != Destination::Prompt => {
                        decision.redirect(resolved.destination.clone(), Reason::Chosen);
                        decision.problem.clone_from(&resolved.notice);
                        decision.notices.extend(resolved.notice.clone());
                    }
                    // The browser went away while the picker was open.
                    _ => {
                        let error = match &resolved {
                            Err(error) => error.clone(),
                            Ok(_) => say!("route-not-picker"),
                        };
                        let destination = self
                            .fallback(
                                &browsers,
                                sender(&decision.source, decision.held.as_ref()),
                                None,
                            )
                            .map_or_else(nowhere, |place| Destination::Place { place });
                        let problem = failure(&chosen.label(), &error);
                        decision.notices.push(and_instead(&problem, &destination));
                        decision.problem = Some(problem);
                        decision.fell_back = true;
                        let from = chosen.label();
                        decision.redirect(destination, Reason::Fallback { from, error });
                    }
                }
                decision.by = Reason::Chosen;
                decision.options = options.clone();
                self.settle_options(&decision.destination, &mut decision.options, trail);
                trail.report(|| EventKind::Decided {
                    link: decision.link.clone(),
                    to: decision.destination.target(),
                    name: decision.destination.name(),
                    options: decision.options.clone(),
                    reason: decision.reason.clone(),
                });
                decision
            })
            .collect();
        self.open(decisions)
    }

    /// Opens the links of a question that nobody can be asked, because there
    /// is no picker.
    pub fn open_without_picker(&self, question: Question) -> Report {
        let why = word!("route-no-picker");
        let browsers = self.ports.catalog.browsers().unwrap_or_default();
        let picker = Destination::Prompt.name();
        let decisions = question
            .decisions
            .into_iter()
            .map(|mut decision| {
                let destination = self
                    .fallback(
                        &browsers,
                        sender(&decision.source, decision.held.as_ref()),
                        None,
                    )
                    .map_or_else(nowhere, |place| Destination::Place { place });
                let problem = failure(&picker, why);
                decision.notices.push(and_instead(&problem, &destination));
                decision.problem = Some(problem);
                let (from, error) = (picker.clone(), why.to_owned());
                decision.redirect(destination, Reason::Fallback { from, error });
                let trail = self.trail(decision.request, decision.index);
                self.settle_options(&decision.destination, &mut decision.options, trail);
                trail.report(|| EventKind::Decided {
                    link: decision.link.clone(),
                    to: decision.destination.target(),
                    name: decision.destination.name(),
                    options: decision.options.clone(),
                    reason: decision.reason.clone(),
                });
                decision
            })
            .collect();
        self.open(decisions)
    }

    /// What the picker lists, after the option for running browsers.
    fn picker_choices(&self, browsers: &[Browser]) -> Vec<Choice> {
        let mut choices = choice::shown(self.settings, browsers);
        if self.settings.picker.running_only {
            let ids: Vec<AppId> = browsers.iter().map(|browser| browser.id.clone()).collect();
            if let Availability::Available(running) = self.ports.session.running(&ids)
                && choices
                    .iter()
                    .any(|choice| running.contains(choice.place.app_id()))
            {
                choices.retain(|choice| running.contains(choice.place.app_id()));
            }
        }
        choices
    }

    /// Lets the pages have the links that belong where they are.
    fn leave_to_pages(&self, group: &mut Vec<Decision>) {
        group.retain(|decision| {
            let (Destination::Place { place }, Some(held)) =
                (&decision.destination, &decision.held)
            else {
                return true;
            };
            if !held.is_in(place) {
                return true;
            }
            self.trail(decision.request, decision.index)
                .report(|| EventKind::Stayed { name: place.name() });
            held.say(Verdict::Stay(decision.link.clone()));
            false
        });
    }

    /// A rule wants these links not to open. That is the one way on which a
    /// link ends without a place.
    fn drop_links(&self, group: Vec<Decision>, report: &mut Report) {
        for decision in group {
            self.trail(decision.request, decision.index)
                .report(|| EventKind::Dropped);
            report.closed.push(decision.closed(Deed::Dropped));
        }
    }

    fn open_group(&self, mut group: Vec<Decision>, report: &mut Report) {
        self.leave_to_pages(&mut group);
        let Some(first) = group.first() else { return };
        let links: Vec<Link> = group.iter().map(|decision| decision.link.clone()).collect();
        let name = first.destination.name();
        let result = match &first.destination {
            Destination::Place { place } => self.ports.launcher.open(place, &links, &first.options),
            Destination::Nothing => {
                self.drop_links(group, report);
                return;
            }
            Destination::Copy => {
                let links: Vec<&str> = links.iter().map(Link::as_str).collect();
                let result = self.ports.clipboard.set_text(&links.join("\n"));
                result.map_err(NotOpened::from)
            }
            Destination::Handler => self
                .ports
                .launcher
                .open_with_handler(&first.link)
                .map_err(NotOpened::from),
            Destination::Automation { automation } => self
                .ports
                .automations
                .run(automation, &first.context())
                .map_err(NotOpened::from),
            Destination::Prompt => unreachable!("the picker's links are kept apart"),
            Destination::Nowhere { error } => {
                self.lose(&group, error, report);
                return;
            }
        };
        let (opened, error) = match result {
            Ok(()) => (group.len(), None),
            Err(failed) => (failed.opened.min(group.len()), Some(failed.error)),
        };
        for decision in group.drain(..opened) {
            if decision.destination == Destination::Copy {
                self.trail(decision.request, decision.index)
                    .report(|| EventKind::Copied);
                report.closed.push(decision.closed(Deed::Copied));
                continue;
            }
            let is_automation = matches!(decision.destination, Destination::Automation { .. });
            self.trail(decision.request, decision.index)
                .report(|| match is_automation {
                    true => EventKind::Ran { name: name.clone() },
                    false => EventKind::Opened { name: name.clone() },
                });
            let has_target = !matches!(decision.destination, Destination::Handler);
            report.opened.push(Opened {
                target: has_target.then(|| decision.destination.target()),
                arrived: decision.arrived,
                link: decision.for_browser,
                name: name.clone(),
                source: decision.source,
                by: decision.by,
                picked: decision.picked,
                problem: decision.problem,
            });
        }
        let (Some(first), Some(error)) = (group.first(), error) else {
            return;
        };
        let error = error.to_string();
        for decision in &group {
            self.trail(decision.request, decision.index)
                .report(|| EventKind::TargetFailed {
                    name: name.clone(),
                    error: error.clone(),
                });
        }
        if first.fell_back {
            self.lose(
                &group,
                &say!("log-reason", name = name, why = error),
                report,
            );
            return;
        }
        let failed = match &first.destination {
            Destination::Place { place } => Some(place),
            _ => None,
        };
        // The profile around a container opens links all the same, and Safari
        // does without a profile.
        let around = failed.and_then(Place::around);
        let is_last = around.is_none();
        let destination = around
            .or_else(|| {
                let browsers = self.ports.catalog.browsers().unwrap_or_default();
                let sender = sender(&first.source, first.held.as_ref());
                self.fallback(&browsers, sender, failed)
            })
            .map_or_else(nowhere, |place| Destination::Place { place });
        let problem = failure(&name, &error);
        report.notice(and_instead(&problem, &destination));
        let again = group
            .into_iter()
            .map(|mut decision| {
                decision.link = decision.for_browser.clone();
                decision.options = OpenOptions {
                    background: decision.options.background,
                    ..OpenOptions::default()
                };
                let (from, error) = (name.clone(), error.clone());
                decision.redirect(destination.clone(), Reason::Fallback { from, error });
                decision.problem = Some(problem.clone());
                decision.fell_back = is_last;
                let trail = self.trail(decision.request, decision.index);
                self.settle_options(&decision.destination, &mut decision.options, trail);
                trail.report(|| EventKind::Decided {
                    link: decision.link.clone(),
                    to: decision.destination.target(),
                    name: decision.destination.name(),
                    options: decision.options.clone(),
                    reason: decision.reason.clone(),
                });
                decision
            })
            .collect();
        self.open_group(again, report);
    }

    fn lose(&self, group: &[Decision], error: &str, report: &mut Report) {
        // A page that waits is the last place that can still open a link.
        let (held, group): (Vec<&Decision>, Vec<&Decision>) =
            group.iter().partition(|decision| decision.held.is_some());
        for decision in held {
            if let Some(held) = &decision.held {
                held.say(Verdict::Stay(decision.for_browser.clone()));
            }
        }
        for decision in &group {
            self.trail(decision.request, decision.index)
                .report(|| EventKind::NotOpened {
                    error: error.to_owned(),
                });
            report.lost.push(Lost {
                arrived: decision.arrived.clone(),
                link: decision.for_browser.clone(),
                source: decision.source.clone(),
                by: decision.by.clone(),
                error: error.to_owned(),
            });
        }
        report.notice(match group.as_slice() {
            [] => return,
            [one] => say!(
                "route-lost-link",
                link = one.for_browser.to_string(),
                error = error
            ),
            more => say!("route-lost-many", count = more.len(), error = error),
        });
    }
}

impl Choosing {
    fn plain(destination: Destination, options: OpenOptions, reason: Reason) -> Choosing {
        Choosing {
            destination,
            link: None,
            options,
            by: reason.clone(),
            reason,
            picked: None,
            among: Vec::new(),
            notices: Vec::new(),
            problem: None,
            fell_back: false,
            script: None,
            by_rule: false,
        }
    }
}

/// The words after "because", for a place that several could have been.
pub fn because(reason: &Reason, picked: Option<&Picked>) -> String {
    match picked {
        Some(picked) => say!(
            "route-because",
            reason = reason.to_string(),
            picked = picked.to_string()
        ),
        None => reason.to_string(),
    }
}

fn nowhere() -> Destination {
    Destination::Nowhere {
        error: say!("route-none-installed"),
    }
}

fn failure(name: &str, error: &str) -> String {
    say!("route-failure", name = name, error = error)
}

fn and_instead(problem: &str, instead: &Destination) -> String {
    match instead {
        Destination::Place { place } => {
            say!(
                "route-instead",
                problem = problem,
                destination = place.name()
            )
        }
        _ => problem.to_owned(),
    }
}

fn changed(
    trail: Trail<'_>,
    stage: Stage,
    before: &Link,
    after: &Link,
    how: impl FnOnce() -> String,
) {
    trail.report(|| EventKind::Changed {
        stage,
        before: before.clone(),
        after: after.clone(),
        how: how(),
    });
}

fn unwrap_stage(link: &mut Link, trail: Trail<'_>) -> bool {
    let Some((inside, services)) = unwrap::unwrap(link) else {
        return false;
    };
    changed(trail, Stage::Unwrap, link, &inside, || {
        say!(
            "route-offline",
            services = services.join(word!("list-comma"))
        )
    });
    *link = inside;
    true
}

fn matched_value(rule: &Rule, hit: &Hit) -> Option<String> {
    match hit {
        Hit::Value { matcher, value } => {
            let matcher = rule.matchers.get(*matcher)?;
            Some(say!(
                "route-matched",
                kind = matcher.kind.key(),
                value = matcher.values.get(*value)?
            ))
        }
        Hit::Origin => None,
    }
}

/// Whether the link would go back to the app it came from. A container is a
/// place of its own: Firefox opens the link there and hands it to nobody.
fn returns(destination: &Destination, source: &Source) -> bool {
    matches!(
        destination,
        Destination::Place { place }
            if is_source(place, source) && place.in_container().is_none()
    )
}

/// A sender can name itself on purpose, for example another profile of its
/// own. Nothing loops, because a browser opens such a link.
fn is_requested_browser(reason: &Reason, destination: &Destination) -> bool {
    *reason == Reason::Requested
        && matches!(
            destination,
            Destination::Place {
                place: Place::Browser { .. } | Place::Private { .. }
            }
        )
}

/// A browser counts only when the system named it for certain. A wrong guess
/// would keep links out of the user's browser, and a browser that gets its
/// own link opens it, so nothing loops. An app may hand the link over again,
/// so there a guess is enough.
fn is_source(place: &Place, source: &Source) -> bool {
    source.app().is_some_and(|app| {
        app.id == *place.app_id()
            && (app.confidence == Confidence::Certain || matches!(place, Place::App { .. }))
    })
}

mod several;
#[cfg(test)]
mod tests;

pub use several::{Picked, usable};
