//! What the user probably did not mean in a rule that can be saved.
//!
//! A [`RuleProblem`](super::RuleProblem) keeps a rule from being saved. A
//! finding does not: the rule is valid, but it never matches, another one
//! hides it, or it covers far more than one site. The checks do not guess, so
//! a rule without a finding can still be wrong.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;

use regex_syntax::hir::Look;
use regex_syntax::hir::literal::{ExtractKind, Extractor};

use super::matching::{groups, site_name};
use super::parameter::ParameterPattern;
use super::{About, Matcher, MatcherKind, Position, Rule, RuleProblem, SourceMatch};
use crate::link::{HostPattern, TextPattern, without_start};
use crate::links::clean::is_tracking_everywhere;
use crate::links::suffix;
use crate::modes::{DEFAULT, Mode};
use crate::ports::App;
use crate::request::{Channel, Key, Keys};
use crate::route::{unusable, usable};
use crate::target::{AppId, Browser, Target};

/// A shorter text is in many links that have nothing in common.
const SHORT: usize = 4;

/// What this computer and its settings add to the rules.
#[derive(Clone, Copy, Debug)]
pub struct Local<'a> {
    /// The key for the alternative browser. It comes before every rule.
    pub taken: Key,
    /// Why nobody knows the held keys here, if that is so.
    pub no_keys: Option<&'a str>,
    /// The same for the titles of windows.
    pub no_titles: Option<&'a str>,
    /// The modes of the user.
    pub modes: &'a [Mode],
    /// Tracking parameters go before a rule sees the link.
    pub cleans: bool,
}

impl<'a> Local<'a> {
    /// Why no condition of this kind can match here.
    pub fn why_not(self, kind: &MatcherKind) -> Option<&'a str> {
        match kind {
            MatcherKind::Keys => self.no_keys,
            MatcherKind::WindowTitle => self.no_titles,
            _ => None,
        }
    }
}

/// Something about one rule of a list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    /// The identity of the rule.
    pub rule: String,
    pub check: Check,
    pub place: Option<Place>,
    pub fix: Option<Fix>,
}

/// A value of a rule, counted from zero.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Place {
    /// It belongs to what the rule leaves out.
    pub in_exceptions: bool,
    pub matcher: usize,
    pub value: usize,
}

impl Place {
    /// Where a problem of a rule is.
    pub fn of(problem: &RuleProblem) -> Option<Place> {
        let (in_exceptions, problem) = match problem {
            RuleProblem::InException(problem) => (true, &**problem),
            problem => (false, problem),
        };
        let (matcher, value) = match problem {
            RuleProblem::BadValue { matcher, value, .. } => (*matcher, *value),
            RuleProblem::NoValue { matcher } | RuleProblem::UnknownMatcher { matcher, .. } => {
                (*matcher, 0)
            }
            _ => return None,
        };
        Some(Place {
            in_exceptions,
            matcher,
            value,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Check {
    /// No link can match the rule.
    CannotMatch(Never),
    /// No link can match this value, but the rule has others.
    ValueCannotMatch(Never),
    /// The text has a scheme or `www.` at its start, which links are compared
    /// without. It can still be inside a link, such as in its query.
    OnlyInside,
    /// Another rule comes first and matches every link of this one. Only a
    /// link from the destination of the other rule gets past it, because a
    /// link never goes back to its sender.
    Hidden {
        by: String,
        name: String,
    },
    /// The same as [`Check::Hidden`], and both open the links alike.
    Equal {
        to: String,
        name: String,
    },
    /// The domain looks like an ending that many sites share, such as `co.uk`.
    PublicSuffix(String),
    ShortText(String),
    /// The link opens elsewhere, with the reason as a sentence.
    NoDestination(String),
}

/// Why nothing matches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Never {
    /// The expression wants a scheme or `www.` at the start.
    Start,
    /// A link that comes this way has no source app.
    NoSource(Channel),
    /// This key opens the alternative browser, before any rule.
    TakenKey(Key),
    /// This computer does not tell what the condition is about.
    Untold(String),
    /// This parameter is removed before the rules see the link.
    Removed(String),
    /// The rule wants two things that do not go together.
    Contradiction,
    /// The rule leaves out everything that it matches.
    Excepted,
    /// The rule is only for modes that are not there any more.
    NoMode,
    Problem(RuleProblem),
}

/// What an editor can do about a finding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Fix {
    /// Another text for the value of the finding.
    Text(String),
    /// The rule goes above the one with this identity.
    MoveAbove(String),
}

impl Check {
    /// The name of the check, which stays the same in every version.
    pub const fn id(&self) -> &'static str {
        match self {
            Check::CannotMatch(_) => "cannot-match",
            Check::ValueCannotMatch(_) => "value-cannot-match",
            Check::OnlyInside => "only-inside",
            Check::Hidden { .. } => "hidden",
            Check::Equal { .. } => "equal",
            Check::PublicSuffix(_) => "public-suffix",
            Check::ShortText(_) => "short-text",
            Check::NoDestination(_) => "no-destination",
        }
    }

    /// Whether an editor asks before it saves such a rule.
    pub const fn needs_consent(&self) -> bool {
        matches!(
            self,
            Check::CannotMatch(_)
                | Check::ValueCannotMatch(_)
                | Check::OnlyInside
                | Check::PublicSuffix(_)
                | Check::ShortText(_)
        )
    }
}

impl fmt::Display for Never {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Never::Start => {
                formatter.write_str("links are compared without https:// and www. at the start")
            }
            Never::NoSource(channel) => {
                let way = match channel {
                    Channel::Airdrop => "from AirDrop",
                    Channel::Handoff => "from Handoff",
                    _ => "from the clipboard",
                };
                write!(formatter, "a link {way} does not come from an app")
            }
            Never::TakenKey(key) => write!(
                formatter,
                "the {} key opens the alternative browser before any rule",
                key.key()
            ),
            Never::Untold(why) => formatter.write_str(why),
            Never::Removed(name) => write!(
                formatter,
                "the parameter {name} follows the user, and Viareto removes it before the rules \
                 see the link"
            ),
            Never::Contradiction => formatter.write_str("two conditions exclude each other"),
            Never::Excepted => formatter.write_str("an exception takes all of its links"),
            Never::NoMode => formatter.write_str("the mode of the rule does not exist"),
            Never::Problem(problem) => problem.fmt(formatter),
        }
    }
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Check::CannotMatch(why) => write!(formatter, "No link matches: {why}."),
            Check::ValueCannotMatch(why) => {
                write!(formatter, "No link matches this condition: {why}.")
            }
            Check::OnlyInside => formatter.write_str(
                "Links are compared without https:// and www. at the start, so this matches only \
                 an address inside another link.",
            ),
            Check::Hidden { name, .. } => write!(
                formatter,
                "The rule “{name}” comes first and takes its links."
            ),
            Check::Equal { name, .. } => {
                write!(
                    formatter,
                    "The rule “{name}” does the same and comes first."
                )
            }
            Check::PublicSuffix(domain) => write!(
                formatter,
                "“{domain}” looks like an ending that many sites share. The rule takes all of them."
            ),
            Check::ShortText(text) => {
                write!(formatter, "“{text}” is short and is in many links.")
            }
            Check::NoDestination(why) => formatter.write_str(why),
        }
    }
}

impl Fix {
    /// The name of the fix, which stays the same in every version.
    pub const fn id(&self) -> &'static str {
        match self {
            Fix::Text(_) => "use-text",
            Fix::MoveAbove(_) => "move-above",
        }
    }
}

/// Says for [`review`] why the links of a rule open elsewhere. Each app is
/// looked for once.
pub fn destinations<'a>(
    browsers: &'a [Browser],
    app: impl Fn(&AppId) -> Option<App> + 'a,
) -> impl Fn(&Rule) -> Option<String> + 'a {
    let looked = RefCell::new(HashMap::new());
    move |rule| {
        let app = |id: &AppId| {
            let mut looked = looked.borrow_mut();
            let found = looked.entry(id.clone()).or_insert_with(|| app(id));
            found.clone()
        };
        // These need nothing on this computer.
        if matches!(rule.target, Target::Nothing | Target::Copy) {
            return None;
        }
        match usable(&rule.target, browsers, app) {
            Ok(notice) => notice,
            Err(why) => Some(unusable(&rule.target, &why)),
        }
    }
}

/// The findings about all rules that are switched on, in their order.
/// `missing` says why a destination cannot be used, if that is so.
pub fn review(
    rules: &[Rule],
    local: Local<'_>,
    missing: impl Fn(&Rule) -> Option<String>,
) -> Vec<Finding> {
    let shapes: Vec<Shape<'_>> = rules.iter().map(|rule| Shape::of(rule, local)).collect();
    let index = Index::of(&shapes);
    let on = rules.iter().enumerate().filter(|(_, rule)| rule.enabled);
    on.flat_map(|(at, rule)| {
        let mut findings = about(rule, &shapes[at]);
        findings.extend(hidden(rules, &shapes, &index, at));
        findings.extend(missing(rule).map(|why| Finding {
            rule: rule.id.clone(),
            check: Check::NoDestination(why),
            place: None,
            fix: None,
        }));
        findings
    })
    .collect()
}

/// The findings about one rule, also when it is switched off, because an
/// editor asks before the user switches it on. The destination is not looked
/// at.
pub fn review_one(rules: &[Rule], id: &str, local: Local<'_>) -> Vec<Finding> {
    let Some(at) = rules.iter().position(|rule| rule.id == id) else {
        return Vec::new();
    };
    let shapes: Vec<Shape<'_>> = rules.iter().map(|rule| Shape::of(rule, local)).collect();
    let mut findings = about(&rules[at], &shapes[at]);
    findings.extend(hidden(rules, &shapes, &Index::of(&shapes), at));
    findings
}

/// Does what the finding offers. `false` when the rule or the value is gone.
pub fn apply(rules: &mut Vec<Rule>, finding: &Finding) -> bool {
    let Some(index) = rules.iter().position(|rule| rule.id == finding.rule) else {
        return false;
    };
    match (&finding.fix, finding.place) {
        (Some(Fix::Text(text)), Some(place)) => {
            let matchers = match place.in_exceptions {
                true => &mut rules[index].except.matchers,
                false => &mut rules[index].matchers,
            };
            let matcher = matchers.get_mut(place.matcher);
            let value = matcher.and_then(|matcher| matcher.values.get_mut(place.value));
            let Some(value) = value else {
                return false;
            };
            value.clone_from(text);
        }
        (Some(Fix::MoveAbove(other)), _) => {
            return super::move_above(rules, &finding.rule, other);
        }
        _ => return false,
    }
    true
}

/// What the conditions of the rule itself show.
fn about(rule: &Rule, shape: &Shape<'_>) -> Vec<Finding> {
    let finding = |check, place, fix| Finding {
        rule: rule.id.clone(),
        check,
        place,
        fix,
    };
    if let Some(problem) = &shape.problem {
        let check = Check::CannotMatch(Never::Problem(problem.clone()));
        return vec![finding(check, Place::of(problem), None)];
    }
    if let Some(why) = &shape.never {
        return vec![finding(Check::CannotMatch(why.clone()), None, None)];
    }
    let mut findings = Vec::new();
    let conditions = shape.groups.iter().map(|group| (group, group.is_dead()));
    for (group, is_dead) in conditions.chain([(&shape.except, false)]) {
        for atom in &group.0 {
            let Some(place) = atom.place else { continue };
            let matchers = match place.in_exceptions {
                true => &rule.except.matchers,
                false => &rule.matchers,
            };
            let matcher = &matchers[place.matcher];
            let text = &matcher.values[place.value];
            if let Value::Never(why) = &atom.value {
                let check = match is_dead {
                    true => Check::CannotMatch(why.clone()),
                    false => Check::ValueCannotMatch(why.clone()),
                };
                let is_start = *why == Never::Start;
                let fix = is_start.then(|| without_start_in(text)).flatten();
                findings.push(finding(check, atom.place, fix.map(Fix::Text)));
            } else if let Some((check, fix)) = about_text(&matcher.kind, text)
                // An exception that takes much is no surprise.
                && (!place.in_exceptions || check == Check::OnlyInside)
            {
                findings.push(finding(check, atom.place, fix));
            }
        }
    }
    findings.sort_by_key(|finding| finding.place);
    findings
}

/// The expression without a scheme and `www.` after its `^`, as people write
/// them.
fn without_start_in(expression: &str) -> Option<String> {
    const STARTS: [&str; 12] = [
        "https?://",
        r"https?:\/\/",
        "https://",
        r"https:\/\/",
        "http://",
        r"http:\/\/",
        "(https?://)",
        "(?:https?://)",
        r"(www\.)?",
        r"(?:www\.)?",
        r"www\.",
        "www.",
    ];
    let mut rest = expression.strip_prefix('^')?;
    while let Some(shorter) = STARTS.iter().find_map(|start| rest.strip_prefix(start)) {
        rest = shorter;
    }
    let text = format!("^{rest}");
    let is_fine = regex_syntax::parse(&text).is_ok_and(|expression| !wants_start(&expression));
    (!rest.is_empty() && is_fine).then_some(text)
}

/// What is odd about a value that can match.
fn about_text(kind: &MatcherKind, text: &str) -> Option<(Check, Option<Fix>)> {
    let text = text.trim();
    let is_short = |text: &str| text.chars().count() < SHORT;
    match kind {
        MatcherKind::Domain => {
            let host = HostPattern::parse(text)?;
            let is_shared =
                host.port().is_none() && suffix::ending(host.host()) == Some(host.host());
            is_shared.then(|| (Check::PublicSuffix(host.host().to_owned()), None))
        }
        MatcherKind::Contains => {
            let rest = without_start(text);
            if rest.len() < text.len() {
                let fix = (!rest.is_empty()).then(|| Fix::Text(rest.to_owned()));
                return Some((Check::OnlyInside, fix));
            }
            is_short(text).then(|| (Check::ShortText(text.to_owned()), None))
        }
        // The start of a path on the disk can be short, such as `C:\`.
        MatcherKind::Prefix if text.contains(['/', '\\']) && !text.contains("://") => None,
        MatcherKind::Prefix => {
            let rest = without_start(text);
            is_short(rest).then(|| (Check::ShortText(rest.to_owned()), None))
        }
        _ => None,
    }
}

/// The first rule that takes every link of this one.
fn hidden(rules: &[Rule], shapes: &[Shape<'_>], index: &Index<'_>, at: usize) -> Option<Finding> {
    let (rule, shape) = (&rules[at], &shapes[at]);
    if !shape.can_match() {
        return None;
    }
    let order = |at: usize| (rules[at].position == Position::AfterApps, at);
    let others = index.candidates(shape).into_iter().filter(|other| {
        rules[*other].enabled
            && order(*other) < order(at)
            && covers_modes(&rules[*other], rule)
            && shapes[*other].covers(shape)
            && !goes_back(&rules[*other], rule)
    });
    let other = others.min_by_key(|other| order(*other))?;
    let (by, name) = (rules[other].id.clone(), rules[other].name.clone());
    let is_equal = shape.covers(&shapes[other])
        && covers_modes(rule, &rules[other])
        && opens_alike(rule, &rules[other]);
    Some(Finding {
        rule: rule.id.clone(),
        // Nothing comes before a rule of the organization.
        fix: (!is_equal && !rules[other].managed).then(|| Fix::MoveAbove(by.clone())),
        check: match is_equal {
            true => Check::Equal { to: by, name },
            false => Check::Hidden { by, name },
        },
        place: None,
    })
}

/// Whether the rule applies in every mode in which the other one does.
fn covers_modes(rule: &Rule, other: &Rule) -> bool {
    let mut modes = other.modes.iter();
    rule.modes.is_empty() || !other.modes.is_empty() && modes.all(|mode| rule.applies_in(mode))
}

/// A link never goes back to its sender, so the earlier rule passes over a
/// link from its own destination. A rule for links from there is not hidden.
fn goes_back(earlier: &Rule, rule: &Rule) -> bool {
    let app = match &earlier.target {
        Target::Browser(target) => &target.browser,
        Target::Private(target) | Target::App(target) => &target.app,
        // The sender does not count among them, but it can stand in for them.
        Target::Running(several) | Target::LastUsed(several) | Target::Shortlist(several) => {
            match several.otherwise.as_deref().map(Target::app_id) {
                Some(Some(app)) => app,
                Some(None) => return false,
                // The primary browser can be any app.
                None => return !rule.sources.is_empty(),
            }
        }
        Target::Prompt
        | Target::Nothing
        | Target::Copy
        | Target::Absent
        | Target::Automation(_)
        | Target::Unknown(_) => return false,
    };
    rule.sources.iter().any(|source| source.app == *app)
}

fn opens_alike(rule: &Rule, other: &Rule) -> bool {
    rule.target.is_same(&other.target)
        && rule.options() == other.options()
        && rule.script == other.script
        && rule.quiet == other.quiet
}

/// The conditions of a rule, ready to compare with those of another one.
struct Shape<'a> {
    problem: Option<RuleProblem>,
    /// Why the conditions together match nothing.
    never: Option<Never>,
    /// One value of each group has to fit.
    groups: Vec<Group<'a>>,
    except: Group<'a>,
}

#[derive(Default)]
struct Group<'a>(Vec<Atom<'a>>);

struct Atom<'a> {
    /// An app has none.
    place: Option<Place>,
    value: Value<'a>,
}

#[derive(Debug, Eq, PartialEq)]
enum Value<'a> {
    Domain(HostPattern),
    Hostname(HostPattern),
    Site(String),
    Parameter(ParameterPattern),
    /// With the host at its start, when the text has all of it.
    Prefix(TextPattern, Option<HostPattern>),
    /// Two of these are compared only as a text.
    Text(&'a MatcherKind, &'a str),
    Keys(Keys),
    Channel(Channel),
    /// In small letters.
    Title(String),
    /// With whether a guess is enough.
    App(&'a AppId, bool),
    Never(Never),
}

impl<'a> Shape<'a> {
    fn of(rule: &'a Rule, local: Local<'_>) -> Shape<'a> {
        let mut problem = match &rule.join {
            super::Join::Unknown(join) => Some(RuleProblem::UnknownJoin(join.clone())),
            _ if rule.matchers.is_empty() && rule.sources.is_empty() => {
                Some(RuleProblem::NoCondition)
            }
            _ => None,
        };
        let guess = rule.accept_likely_source;
        let mut read = |matchers: &'a [Matcher], sources: &'a [SourceMatch], in_exceptions| {
            let mut conditions: Vec<(About, Vec<Atom<'a>>)> = Vec::new();
            for (index, matcher) in matchers.iter().enumerate() {
                match atoms(in_exceptions, index, matcher, local) {
                    Ok(atoms) => conditions.push((matcher.kind.about(), atoms)),
                    Err(wrong) if in_exceptions && problem.is_none() => {
                        problem = Some(RuleProblem::InException(Box::new(wrong)));
                    }
                    Err(wrong) => problem = problem.take().or(Some(wrong)),
                }
            }
            if !sources.is_empty() {
                let apps = sources.iter().map(|source| Atom {
                    place: None,
                    value: Value::App(&source.app, guess),
                });
                conditions.push((About::App, apps.collect()));
            }
            conditions
        };
        let conditions = read(&rule.matchers, &rule.sources, false);
        let except = read(&rule.except.matchers, &rule.except.sources, true);
        let all = |group: Vec<(About, Vec<Atom<'a>>)>| {
            Group(group.into_iter().flat_map(|(_, atoms)| atoms).collect())
        };
        let mut shape = Shape {
            problem,
            never: None,
            groups: groups(&rule.join, conditions)
                .into_iter()
                .map(all)
                .collect(),
            except: all(except),
        };
        let is_there = |id: &String| id == DEFAULT || local.modes.iter().any(|mode| mode.id == *id);
        if !rule.modes.is_empty() && !rule.modes.iter().any(is_there) {
            shape.never = Some(Never::NoMode);
        } else if !shape.groups.iter().any(Group::is_dead) {
            shape.never = shape.contradiction();
        }
        shape
    }

    /// Why no click has all of what the groups want. Only what is certain
    /// counts.
    fn contradiction(&self) -> Option<Never> {
        if self.groups.iter().any(|group| self.except.covers(group)) {
            return Some(Never::Excepted);
        }
        for (at, one) in self.groups.iter().enumerate() {
            for other in &self.groups[at + 1..] {
                if one.alive().all(|a| other.alive().all(|b| a.excludes(b))) {
                    let mut both = one.alive().chain(other.alive());
                    let way = both.find_map(|value| match value {
                        Value::Channel(way) => Some(*way),
                        _ => None,
                    });
                    let mut both = one.alive().chain(other.alive());
                    let has_app = both.any(|value| matches!(value, Value::App(..)));
                    return Some(match way {
                        Some(way) if has_app => Never::NoSource(way),
                        _ => Never::Contradiction,
                    });
                }
            }
        }
        None
    }

    fn can_match(&self) -> bool {
        self.problem.is_none() && self.never.is_none() && !self.groups.iter().any(Group::is_dead)
    }

    /// Whether every link of the other rule matches this one too: whatever
    /// this rule wants, the other one wants something that is part of it. And
    /// what this one leaves out, the other one leaves out as well.
    fn covers(&self, other: &Shape<'_>) -> bool {
        self.can_match()
            && self
                .groups
                .iter()
                .all(|own| other.groups.iter().any(|group| own.covers(group)))
            && self
                .except
                .alive()
                .all(|own| other.except.alive().any(|value| value.covers(own)))
    }

    /// Finds the groups that the index has. Their values are all about the
    /// address or the parameters of the link.
    fn link_groups(&self) -> impl Iterator<Item = &Group<'a>> {
        self.groups.iter().filter(|group| {
            let mut values = group.alive();
            values.all(Value::is_about_link)
        })
    }
}

impl<'a> Group<'a> {
    /// The values that something can match.
    fn alive(&self) -> impl Iterator<Item = &Value<'a>> {
        let values = self.0.iter().map(|atom| &atom.value);
        values.filter(|value| !matches!(value, Value::Never(_)))
    }

    fn is_dead(&self) -> bool {
        self.alive().next().is_none()
    }

    fn covers(&self, other: &Group<'_>) -> bool {
        let mut wanted = other.alive();
        wanted.all(|value| self.alive().any(|own| own.covers(value)))
    }
}

/// The values of a matcher, or what is wrong with one of them.
fn atoms<'a>(
    in_exceptions: bool,
    index: usize,
    matcher: &'a Matcher,
    local: Local<'_>,
) -> Result<Vec<Atom<'a>>, RuleProblem> {
    if let MatcherKind::Unknown(kind) = &matcher.kind {
        let kind = kind.clone();
        return Err(RuleProblem::UnknownMatcher {
            matcher: index,
            kind,
        });
    }
    if matcher.values.is_empty() {
        return Err(RuleProblem::NoValue { matcher: index });
    }
    let values = matcher.values.iter().enumerate();
    values
        .map(|(place, text)| {
            let value = Value::of(&matcher.kind, text).map_err(|why| RuleProblem::BadValue {
                matcher: index,
                value: place,
                why,
            })?;
            Ok(Atom {
                place: Some(Place {
                    in_exceptions,
                    matcher: index,
                    value: place,
                }),
                value: match (local.why_not(&matcher.kind), value) {
                    (Some(why), _) => Value::Never(Never::Untold(why.to_owned())),
                    (None, Value::Keys(keys)) if keys.contains(local.taken) => {
                        Value::Never(Never::TakenKey(local.taken))
                    }
                    (None, Value::Parameter(parameter))
                        if local.cleans
                            && is_tracking_everywhere(&parameter.name().to_lowercase()) =>
                    {
                        Value::Never(Never::Removed(parameter.name().to_owned()))
                    }
                    (None, value) => value,
                },
            })
        })
        .collect()
}

impl<'a> Value<'a> {
    fn of(kind: &'a MatcherKind, text: &'a str) -> Result<Value<'a>, String> {
        let checked = |value| {
            // The rule itself has the words for what is wrong.
            super::Pattern::compile(kind, text).map(|_| value)
        };
        let dead = || Value::Never(Never::Start);
        match kind {
            MatcherKind::Domain => HostPattern::parse(text).map(Value::Domain),
            MatcherKind::Hostname => HostPattern::parse(text).map(Value::Hostname),
            MatcherKind::Site => site_name(text).ok().map(Value::Site),
            MatcherKind::Parameter => ParameterPattern::parse(text).ok().map(Value::Parameter),
            MatcherKind::Prefix => TextPattern::prefix(text).map(|text| {
                let site = text.site();
                Value::Prefix(text, site)
            }),
            // Building an engine takes longer than all the other checks. Only
            // a counted repetition can make it too large.
            MatcherKind::Regex if text.contains('{') && checked(dead()).is_err() => None,
            MatcherKind::Regex => match regex_syntax::parse(text) {
                Ok(expression) if !text.trim().is_empty() => Some(match wants_start(&expression) {
                    true => dead(),
                    false => Value::Text(kind, text),
                }),
                _ => None,
            },
            MatcherKind::Contains if text.trim().is_empty() => None,
            MatcherKind::Contains => Some(Value::Text(kind, text.trim())),
            MatcherKind::Keys => Keys::parse(text).map(Value::Keys),
            MatcherKind::Channel => Channel::from_key(text).map(Value::Channel),
            MatcherKind::WindowTitle if text.trim().is_empty() => None,
            MatcherKind::WindowTitle => Some(Value::Title(text.trim().to_lowercase())),
            MatcherKind::Unknown(_) => None,
        }
        .map_or_else(|| checked(dead()), Ok)
    }

    const fn is_about_link(&self) -> bool {
        matches!(
            self,
            Value::Domain(_)
                | Value::Hostname(_)
                | Value::Site(_)
                | Value::Parameter(_)
                | Value::Prefix(..)
                | Value::Text(..)
        )
    }

    /// Whether every click with the other value has this one too.
    fn covers(&self, other: &Value<'_>) -> bool {
        match (self, other) {
            (Value::Domain(own), Value::Domain(other) | Value::Hostname(other)) => {
                own.contains(other)
            }
            (Value::Hostname(own), Value::Hostname(other)) => own.takes_all_of(other),
            (Value::Domain(own), Value::Prefix(_, Some(site))) => own.contains(site),
            (Value::Hostname(own), Value::Prefix(_, Some(site))) => own.takes_all_of(site),
            (Value::Site(own), Value::Site(other)) => own == other,
            (Value::Site(own), Value::Domain(host) | Value::Hostname(host)) => {
                suffix::site(host.host()) == Some(own.as_str())
            }
            (Value::Site(own), Value::Prefix(_, Some(host))) => {
                suffix::site(host.host()) == Some(own.as_str())
            }
            (Value::Parameter(own), Value::Parameter(other)) => own.covers(other),
            (Value::Prefix(own, _), Value::Prefix(other, _)) => own.is_start_of(other),
            (Value::Text(kind, own), Value::Text(other_kind, other)) => {
                kind == other_kind && own == other
            }
            (Value::Keys(own), Value::Keys(other)) => own == other,
            (Value::Channel(own), Value::Channel(other)) => own == other,
            (Value::Title(own), Value::Title(other)) => other.contains(own.as_str()),
            (Value::App(own, guess), Value::App(other, other_guess)) => {
                own == other && (*guess || !other_guess)
            }
            _ => false,
        }
    }

    /// Whether no click has both.
    fn excludes(&self, other: &Value<'_>) -> bool {
        match (self, other) {
            (Value::Keys(one), Value::Keys(other)) => one != other,
            (Value::Channel(one), Value::Channel(other)) => one != other,
            (Value::Channel(way), Value::App(..)) | (Value::App(..), Value::Channel(way)) => {
                !way.has_app()
            }
            (
                Value::Domain(one) | Value::Hostname(one),
                Value::Domain(other) | Value::Hostname(other),
            ) => !one.meets(other),
            (Value::Site(one), Value::Site(other)) => one != other,
            (Value::Site(name), Value::Domain(host) | Value::Hostname(host))
            | (Value::Domain(host) | Value::Hostname(host), Value::Site(name)) => {
                suffix::site(host.host()).is_some_and(|other| other != name)
            }
            _ => false,
        }
    }
}

/// The rules by the text of their conditions. Comparing each rule with each
/// other one takes too long while the user types.
struct Index<'a> {
    values: HashMap<(u8, &'a str), Vec<usize>>,
    /// The rules that match some links whatever their address is.
    others: Vec<usize>,
}

const HOST: u8 = 0;
const PREFIX: u8 = 1;
const TEXT: u8 = 2;
const SITE: u8 = 3;
const PARAMETER: u8 = 4;

impl<'a> Index<'a> {
    fn of(shapes: &'a [Shape<'_>]) -> Index<'a> {
        let mut values: HashMap<(u8, &str), Vec<usize>> = HashMap::new();
        let mut others = Vec::new();
        for (at, shape) in shapes.iter().enumerate() {
            // A rule that this one covers has a part of each of its groups, so
            // one group is enough to find it.
            let Some(group) = shape.link_groups().next() else {
                others.push(at);
                continue;
            };
            for value in group.alive() {
                let key = match value {
                    Value::Domain(host) | Value::Hostname(host) => (HOST, host.host()),
                    Value::Site(name) => (SITE, name.as_str()),
                    Value::Parameter(parameter) => (PARAMETER, parameter.name()),
                    Value::Prefix(text, _) => (PREFIX, text.unicode()),
                    Value::Text(_, text) => (TEXT, *text),
                    _ => continue,
                };
                values.entry(key).or_default().push(at);
            }
        }
        Index { values, others }
    }

    /// The rules that can cover this one. The caller has to look closer.
    fn candidates(&self, shape: &Shape<'_>) -> Vec<usize> {
        let mut found = self.others.clone();
        let mut add = |kind: u8, text: &str| {
            found.extend(self.values.get(&(kind, text)).into_iter().flatten());
        };
        // A group that is covered has each of its values covered.
        for group in shape.link_groups() {
            let host = match group.alive().next() {
                Some(Value::Domain(host) | Value::Hostname(host)) => Some(host),
                Some(Value::Prefix(text, site)) => {
                    let text = text.unicode();
                    let ends = text.char_indices().skip(1).map(|(end, _)| end);
                    ends.chain([text.len()])
                        .for_each(|end| add(PREFIX, &text[..end]));
                    site.as_ref()
                }
                Some(Value::Text(_, text)) => {
                    add(TEXT, text);
                    None
                }
                Some(Value::Site(name)) => {
                    add(SITE, name);
                    None
                }
                Some(Value::Parameter(parameter)) => {
                    add(PARAMETER, parameter.name());
                    None
                }
                _ => None,
            };
            let mut domain = host.map(HostPattern::host);
            if let Some(name) = domain.and_then(suffix::site) {
                add(SITE, name);
            }
            while let Some(host) = domain {
                add(HOST, host);
                domain = host.split_once('.').map(|(_, rest)| rest);
            }
        }
        found
    }
}

/// Whether the expression matches only a text that starts with a scheme or
/// with `www.` and a site. No link looks like that when it is compared.
fn wants_start(expression: &regex_syntax::hir::Hir) -> bool {
    let looks = expression.properties().look_set_prefix();
    if !looks.contains(Look::Start) {
        return false;
    }
    let starts = Extractor::new()
        .kind(ExtractKind::Prefix)
        .extract(expression);
    let is_cut = |start: &[u8]| {
        let start = String::from_utf8_lossy(start).to_ascii_lowercase();
        let site = start.strip_prefix("www.").and_then(|rest| {
            let end = rest.find('/').unwrap_or(rest.len());
            rest[..end].split_once('.')
        });
        ["http://", "https://"]
            .iter()
            .any(|scheme| start.starts_with(scheme))
            || site.is_some_and(|(name, _)| !name.is_empty())
    };
    starts.literals().is_some_and(|starts| {
        !starts.is_empty() && starts.iter().all(|start| is_cut(start.as_bytes()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Link;
    use crate::request::{Confidence, Source, SourceApp};
    use crate::rules::{Join, Rules, SourceMatch, Subject};
    use MatcherKind::{Contains, Domain, Hostname, Parameter, Prefix, Regex, Site};

    const LOCAL: Local<'_> = Local {
        taken: Key::Fn,
        no_keys: None,
        no_titles: None,
        modes: &[],
        cleans: false,
    };

    fn rule(id: &str, kind: MatcherKind, values: &[&str]) -> Rule {
        let mut rule = Rule::new(id, id.to_uppercase(), Target::browser("firefox"));
        rule.matchers = vec![Matcher::new(kind, values)];
        rule
    }

    fn from(id: &str, apps: &[&str]) -> Rule {
        let mut rule = Rule::new(id, id.to_uppercase(), Target::browser("firefox"));
        rule.sources = apps
            .iter()
            .map(|app| SourceMatch {
                app: (*app).into(),
                label: None,
                extra: crate::target::Extra::new(),
            })
            .collect();
        rule
    }

    /// The rule and the check of each finding.
    fn found(rules: &[Rule]) -> Vec<(String, &'static str)> {
        let findings = review(rules, LOCAL, |_| None);
        let findings = findings.into_iter();
        findings
            .map(|finding| (finding.rule, finding.check.id()))
            .collect()
    }

    /// The check of a rule with this value alone, and the text that it offers.
    fn alone(kind: MatcherKind, value: &str) -> Option<(&'static str, Option<String>)> {
        let mut findings = review(&[rule("a", kind, &[value])], LOCAL, |_| None).into_iter();
        let first = findings.next()?;
        assert_eq!(findings.next(), None, "{value}");
        let fix = first.fix.map(|fix| match fix {
            Fix::Text(text) => text,
            Fix::MoveAbove(_) => panic!("{value}"),
        });
        Some((first.check.id(), fix))
    }

    #[test]
    fn a_rule_hides_another_one_only_in_its_own_modes() {
        let modes = ["work", "home"].map(|id| Mode {
            id: id.to_owned(),
            ..Mode::default()
        });
        let local = Local {
            modes: &modes,
            ..LOCAL
        };
        let limited = |id: &str, modes: &[&str]| {
            let mut rule = rule(id, Domain, &["a.example"]);
            rule.modes = modes.iter().map(|&mode| mode.to_owned()).collect();
            rule
        };
        let found = |first: &[&str], second: &[&str]| {
            let rules = [limited("a", first), limited("b", second)];
            let findings = review(&rules, local, |_| None);
            findings.first().map(|finding| finding.check.id())
        };
        assert_eq!(found(&[], &["work"]), Some("hidden"));
        assert_eq!(found(&["work"], &["work"]), Some("equal"));
        assert_eq!(found(&["home", "work"], &["work"]), Some("hidden"));
        assert_eq!(found(&["work"], &[]), None);
        assert_eq!(found(&["work"], &["work", "default"]), None);
        assert_eq!(found(&["work"], &["home"]), None);
        assert_eq!(found(&["gone"], &["home"]), Some("cannot-match"));
        assert_eq!(found(&["gone", "work"], &["home"]), None);
    }

    #[test]
    fn a_value_is_reported_when_it_cannot_match_or_takes_too_much() {
        let cases = [
            (
                Regex,
                r"^https?://(www\.)?github\.com/",
                Some("cannot-match"),
                Some(r"^github\.com/"),
            ),
            (Regex, r"^http:\/\/x", Some("cannot-match"), Some("^x")),
            (Regex, r"^http://", Some("cannot-match"), None),
            (Regex, r"^(http://a|https://b)", Some("cannot-match"), None),
            (
                Regex,
                r"^www\.x\.com",
                Some("cannot-match"),
                Some(r"^x\.com"),
            ),
            (Regex, r"^(https?://|www\.x\.y)", Some("cannot-match"), None),
            (Regex, r"^(https?://)?(www\.)?github\.com", None, None),
            (Regex, r"https://github\.com", None, None),
            (Regex, "(?i)^https://x", None, None),
            (Regex, "^HTTPS://x", Some("cannot-match"), None),
            (Regex, r"(?m)^https://x", None, None),
            (Regex, r"^www\.", None, None),
            (Regex, r"^https?://a|b", None, None),
            (Regex, "(", Some("cannot-match"), None),
            (Regex, r"\w{9999}", Some("cannot-match"), None),
            (Regex, "a", None, None),
            (
                Contains,
                "https://x.com/a",
                Some("only-inside"),
                Some("x.com/a"),
            ),
            (Contains, "://x.com", Some("only-inside"), Some("x.com")),
            (Contains, "WWW.x.com", Some("only-inside"), Some("x.com")),
            (Contains, "https://", Some("only-inside"), None),
            (Contains, "?to=https://", None, None),
            (Contains, " ", Some("cannot-match"), None),
            (Contains, "pr", Some("short-text"), None),
            (Contains, "pull", None, None),
            (Prefix, "git", Some("short-text"), None),
            (Prefix, "https://x", Some("short-text"), None),
            (Prefix, "https://x.com", None, None),
            (Prefix, r"C:\", None, None),
            (Prefix, "x/", None, None),
            (Domain, "co.uk", Some("public-suffix"), None),
            (Domain, "*.com", Some("public-suffix"), None),
            (Domain, "de", Some("public-suffix"), None),
            (Domain, "co.jp", Some("public-suffix"), None),
            (Domain, "or.jp", Some("public-suffix"), None),
            (Domain, "k12.ca.us", Some("public-suffix"), None),
            (Domain, "рф", Some("public-suffix"), None),
            (Site, "youtube", None, None),
            (Site, "youtube.com", Some("cannot-match"), None),
            (Parameter, "account=work", None, None),
            (Parameter, "=work", Some("cannot-match"), None),
            (Domain, "com.example", None, None),
            (Domain, "example.co.uk", None, None),
            (Domain, "or.de", None, None),
            (Domain, "localhost", None, None),
            (Domain, "co.uk:8080", None, None),
            (Domain, "https://www.example.com/", None, None),
            (Hostname, "com", None, None),
        ];
        for (kind, value, check, fix) in cases {
            let wanted = check.map(|check| (check, fix.map(str::to_owned)));
            assert_eq!(alone(kind.clone(), value), wanted, "{kind:?} {value}");
        }
    }

    #[test]
    fn one_dead_value_does_not_stop_the_others() {
        let mixed = rule("a", Regex, &["^https://x", "x"]);
        assert_eq!(found(&[mixed]), [("a".to_owned(), "value-cannot-match")]);
    }

    #[test]
    fn a_link_from_airdrop_has_no_app() {
        let mut both = from("a", &["mail"]);
        both.matchers = vec![Matcher::new(MatcherKind::Channel, &["airdrop", "handoff"])];
        let findings = review(&[both.clone()], LOCAL, |_| None);
        let why = Check::CannotMatch(Never::NoSource(Channel::Airdrop));
        assert_eq!(findings[0].check, why);
        both.join = Join::Any;
        assert_eq!(found(&[both.clone()]), []);
        both.join = Join::Each;
        both.matchers[0].values.push("click".to_owned());
        assert_eq!(found(&[both]), []);
    }

    #[test]
    fn a_rule_behind_a_broader_one_is_hidden() {
        type Values = &'static [&'static str];
        let cases: [(MatcherKind, Values, MatcherKind, Values, bool); 37] = [
            (Site, &["x"], Site, &["x"], true),
            (Site, &["x"], Site, &["y"], false),
            (Site, &["x"], Domain, &["x.co.uk"], true),
            (Site, &["x"], Hostname, &["a.x.de"], true),
            (Site, &["x"], Domain, &["x.example.com"], false),
            (Site, &["x"], Prefix, &["www.x.com/a"], true),
            (Site, &["x", "y"], Domain, &["y.com", "x.com"], true),
            (Domain, &["x.com"], Site, &["x"], false),
            (Parameter, &["a"], Parameter, &["a=1", "a=2"], true),
            (Parameter, &["a=1*"], Parameter, &["a=12"], true),
            (Parameter, &["a=1"], Parameter, &["a"], false),
            (Parameter, &["a"], Domain, &["x.com"], false),
            (Domain, &["x.com"], Domain, &["a.x.com"], true),
            (Domain, &["x.com"], Domain, &["notx.com"], false),
            (Domain, &["a.x.com"], Domain, &["x.com"], false),
            (Domain, &["x.com"], Hostname, &["x.com"], true),
            (Hostname, &["x.com"], Domain, &["x.com"], false),
            (Hostname, &["x.com"], Hostname, &["www.x.com"], true),
            (Domain, &["x.com"], Domain, &["x.com:81"], true),
            (Domain, &["x.com:81"], Domain, &["x.com"], false),
            (Domain, &["x.com"], Prefix, &["a.x.com/b"], true),
            // It also matches x.com.example.
            (Domain, &["x.com"], Prefix, &["x.com"], false),
            (Hostname, &["x.com"], Prefix, &["https://x.com/b"], true),
            (Hostname, &["x.com"], Prefix, &["a.x.com/b"], false),
            (Hostname, &["x.com:81"], Prefix, &["x.com/b"], false),
            (
                Prefix,
                &["пример.рф/%D0%B0"],
                Prefix,
                &["пример.рф/аб"],
                true,
            ),
            (Domain, &["пример.рф"], Prefix, &["пример.рф/a"], true),
            (Prefix, &["x.com/a"], Prefix, &["x.com/ab"], true),
            (Prefix, &["x.com/ab"], Prefix, &["x.com/a"], false),
            (Prefix, &["x.com"], Domain, &["x.com"], false),
            (Regex, &["a.*b"], Regex, &["a.*b"], true),
            (Regex, &[".*"], Regex, &["a"], false),
            (Contains, &["pull"], Contains, &["pull"], true),
            (Contains, &["pull"], Contains, &["pulls"], false),
            (Contains, &["pull"], Regex, &["pull"], false),
            (
                Domain,
                &["x.com", "y.com"],
                Domain,
                &["y.com", "a.x.com"],
                true,
            ),
            (Domain, &["x.com"], Domain, &["a.x.com", "y.com"], false),
        ];
        for (kind, values, other_kind, others, is_hidden) in cases {
            let first = rule("a", kind, values);
            let mut second = rule("b", other_kind, others);
            second.target = Target::Prompt;
            let findings = review(&[first, second], LOCAL, |_| None);
            let hidden: Vec<&str> = findings.iter().map(|one| one.rule.as_str()).collect();
            let wanted: &[&str] = if is_hidden { &["b"] } else { &[] };
            assert_eq!(hidden, wanted, "{values:?} {others:?}");
        }
    }

    #[test]
    fn a_parameter_makes_a_rule_narrower() {
        let all = rule("all", Domain, &["x.com"]);
        let mut some = rule("some", Domain, &["a.x.com"]);
        some.matchers.push(Matcher::new(Parameter, &["account"]));
        let hidden = [("some".to_owned(), "equal")];
        assert_eq!(found(&[all.clone(), some.clone()]).len(), hidden.len());
        assert_eq!(found(&[some, all]), []);

        // The rules see a link without what only follows the user.
        let campaign = rule("a", Parameter, &["utm_source=news", "UTM_medium"]);
        assert_eq!(found(std::slice::from_ref(&campaign)), []);
        let cleans = Local {
            cleans: true,
            ..LOCAL
        };
        let findings = review(&[campaign], cleans, |_| None);
        let why = Never::Removed("utm_source".to_owned());
        assert_eq!(findings[0].check, Check::CannotMatch(why));
        let text = findings[0].check.to_string();
        assert!(text.contains("utm_source follows the user"), "{text}");
    }

    #[test]
    fn the_app_and_the_way_of_a_link_count_too() {
        let all = rule("all", Domain, &["x.com"]);
        let mut some = from("some", &["mail"]);
        some.matchers = all.matchers.clone();
        let ids = |rules: &[Rule]| -> Vec<String> {
            found(rules).into_iter().map(|(rule, _)| rule).collect()
        };
        assert_eq!(ids(&[all.clone(), some.clone()]), ["some"]);
        assert_eq!(ids(&[some.clone(), all.clone()]), [""; 0]);
        // A rule for an app takes each of its links.
        assert_eq!(
            ids(&[from("app", &["chat", "mail"]), some.clone()]),
            ["some"]
        );
        assert_eq!(ids(&[from("app", &["chat"]), some.clone()]), [""; 0]);
        // The first rule wants to be certain about the app.
        some.accept_likely_source = true;
        assert_eq!(ids(&[from("app", &["mail"]), some.clone()]), [""; 0]);

        let mut handoff = all.clone();
        handoff.id = "handoff".to_owned();
        handoff
            .matchers
            .push(Matcher::new(MatcherKind::Channel, &["handoff"]));
        assert_eq!(ids(&[all.clone(), handoff.clone()]), ["handoff"]);
        assert_eq!(ids(&[handoff, all.clone()]), [""; 0]);

        // A link from Firefox does not go back there.
        let mut back = from("back", &["firefox"]);
        back.matchers = all.matchers.clone();
        assert_eq!(ids(&[all, back]), [""; 0]);
    }

    #[test]
    fn conditions_that_exclude_each_other_are_found() {
        use MatcherKind::{Channel as Way, Keys as Held, WindowTitle};
        type Conditions = &'static [(MatcherKind, &'static [&'static str])];
        let taken = || Some(Never::TakenKey(Key::Fn));
        let never = || Some(Never::Contradiction);
        let cases: [(Join, Conditions, Conditions, Option<Never>); 19] = [
            (
                Join::All,
                &[(Site, &["x"]), (Domain, &["y.com"])],
                &[],
                never(),
            ),
            (Join::All, &[(Site, &["x"]), (Domain, &["com"])], &[], None),
            // A link can have a parameter twice.
            (
                Join::All,
                &[(Parameter, &["a=1"]), (Parameter, &["a=2"])],
                &[],
                None,
            ),
            (Join::Each, &[(Held, &["fn"])], &[], taken()),
            (Join::Each, &[(Held, &["shift+fn"])], &[], taken()),
            (Join::Each, &[(Held, &["shift"])], &[], None),
            (
                Join::Any,
                &[(Held, &["fn"]), (Domain, &["x.com"])],
                &[],
                None,
            ),
            (Join::Any, &[(Held, &["fn"])], &[], taken()),
            (
                Join::All,
                &[(Held, &["alt"]), (Held, &["shift"])],
                &[],
                never(),
            ),
            (
                Join::Each,
                &[(Held, &["alt"]), (Held, &["shift"])],
                &[],
                None,
            ),
            (
                Join::All,
                &[(Way, &["share"]), (Way, &["share", "click"])],
                &[],
                None,
            ),
            (
                Join::All,
                &[(Domain, &["x.com"]), (Domain, &["y.com"])],
                &[],
                never(),
            ),
            (
                Join::All,
                &[(Domain, &["x.com"]), (Hostname, &["a.x.com"])],
                &[],
                None,
            ),
            (
                Join::All,
                &[(Domain, &["a.x.com"]), (Domain, &["x.com:81"])],
                &[],
                None,
            ),
            (
                Join::All,
                &[(Domain, &["x.com"]), (Contains, &["y.com"])],
                &[],
                None,
            ),
            (
                Join::Each,
                &[(Domain, &["a.x.com"])],
                &[(Domain, &["x.com"])],
                Some(Never::Excepted),
            ),
            (
                Join::Each,
                &[(Domain, &["x.com"])],
                &[(Domain, &["a.x.com"])],
                None,
            ),
            (
                Join::Any,
                &[(Domain, &["x.com"]), (WindowTitle, &["Acme Inc"])],
                &[(Domain, &["x.com"])],
                None,
            ),
            (
                Join::All,
                &[(Domain, &["x.com"]), (WindowTitle, &["Acme Inc"])],
                &[(WindowTitle, &["acme"])],
                Some(Never::Excepted),
            ),
        ];
        let list = |conditions: Conditions| -> Vec<Matcher> {
            let conditions = conditions.iter();
            conditions
                .map(|(kind, values)| Matcher::new(kind.clone(), values))
                .collect()
        };
        for (join, conditions, except, why) in cases {
            let mut rule = Rule::new("a", "A", Target::Prompt);
            rule.join = join;
            rule.matchers = list(conditions);
            rule.except.matchers = list(except);
            let findings = review_one(std::slice::from_ref(&rule), "a", LOCAL);
            let dead = findings.into_iter().find_map(|one| match one.check {
                Check::CannotMatch(why) => Some(why),
                _ => None,
            });
            assert_eq!(dead, why, "{:?} {:?}", rule.join, rule.matchers);
        }
    }

    #[test]
    fn a_condition_needs_a_computer_that_tells_it() {
        let wayland = Local {
            no_keys: Some("nobody tells the keys"),
            no_titles: Some("nobody tells the title"),
            ..LOCAL
        };
        let check = |rule: &Rule| {
            let findings = review_one(std::slice::from_ref(rule), "a", wayland);
            let checks = findings.into_iter().map(|one| one.check);
            checks.collect::<Vec<_>>()
        };
        let keys = Never::Untold("nobody tells the keys".to_owned());
        let title = Never::Untold("nobody tells the title".to_owned());
        let mut one = rule("a", MatcherKind::Keys, &["none"]);
        assert_eq!(check(&one), [Check::CannotMatch(keys.clone())]);
        one.matchers = vec![Matcher::new(MatcherKind::WindowTitle, &["Acme"])];
        assert_eq!(check(&one), [Check::CannotMatch(title)]);
        // Another condition is enough.
        one.matchers = vec![
            Matcher::new(Domain, &["x.com"]),
            Matcher::new(MatcherKind::Keys, &["shift"]),
        ];
        one.join = Join::Any;
        assert_eq!(check(&one), [Check::ValueCannotMatch(keys.clone())]);
        // What nobody knows leaves no link out.
        one.except.matchers = vec![one.matchers.pop().unwrap()];
        assert_eq!(check(&one), [Check::ValueCannotMatch(keys)]);
    }

    #[test]
    fn joins_and_exceptions_count_when_rules_are_compared() {
        use MatcherKind::Keys as Held;
        let make = |id: &str, join: Join, conditions: &[(MatcherKind, &str)]| {
            let mut rule = Rule::new(id, id, Target::Prompt);
            rule.join = join;
            let one = |(kind, value): &(MatcherKind, &str)| Matcher::new(kind.clone(), &[value]);
            rule.matchers = conditions.iter().map(one).collect();
            rule
        };
        let hides = |first: &Rule, second: &Rule| {
            let list = [first.clone(), second.clone()];
            let findings = review_one(&list, &second.id, LOCAL);
            let mut checks = findings.iter().map(|one| one.check.id());
            checks.any(|check| check == "hidden" || check == "equal")
        };
        let site = make("site", Join::Each, &[(Domain, "x.com")]);
        let both = make(
            "both",
            Join::All,
            &[(Contains, "issues"), (Domain, "a.x.com")],
        );
        let some = make("some", Join::Any, &[(Held, "shift"), (Domain, "x.com")]);
        let keys = make("keys", Join::Each, &[(Held, "shift"), (Domain, "x.com")]);
        assert!(hides(&site, &both) && hides(&site, &keys) && hides(&some, &keys));
        assert!(hides(&some, &site) && hides(&some, &both));
        assert!(!hides(&both, &site) && !hides(&site, &some) && !hides(&keys, &site));

        let mut less = site.clone();
        less.id = "less".to_owned();
        less.except.matchers = vec![Matcher::new(Domain, &["a.x.com"])];
        assert!(hides(&site, &less) && !hides(&less, &site));
        let mut least = less.clone();
        least.id = "least".to_owned();
        assert!(hides(&less, &least));
        least.except.matchers = vec![Matcher::new(Domain, &["b.a.x.com"])];
        assert!(!hides(&less, &least) && hides(&least, &less));
    }

    #[test]
    fn an_exception_with_a_mistake_is_named() {
        let mut rule = rule("a", Domain, &["x.com"]);
        rule.except.matchers = vec![
            Matcher::new(Contains, &["a"]),
            Matcher::new(Regex, &["^https://x.com/a"]),
        ];
        let mut rules = [rule].to_vec();
        let findings = review(&rules, LOCAL, |_| None);
        let place = Place {
            in_exceptions: true,
            matcher: 1,
            value: 0,
        };
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Check::ValueCannotMatch(Never::Start));
        assert_eq!(findings[0].place, Some(place));
        assert!(apply(&mut rules, &findings[0]));
        assert_eq!(rules[0].except.matchers[1].values, ["^x.com/a"]);
        rules[0].except.matchers[1].values = vec!["(".to_owned()];
        let findings = review(&rules, LOCAL, |_| None);
        assert_eq!(findings[0].check.id(), "cannot-match");
        assert_eq!(findings[0].place, Some(place));
    }

    #[test]
    fn a_rule_that_is_off_or_later_hides_nothing() {
        let (mut first, second) = (
            rule("a", Domain, &["x.com"]),
            rule("b", Domain, &["a.x.com"]),
        );
        first.position = Position::AfterApps;
        assert_eq!(found(&[first.clone(), second.clone()]), []);
        // The list has the other order, and the position decides.
        assert_eq!(found(&[second.clone(), first.clone()]), []);
        let mut late = second.clone();
        late.position = Position::AfterApps;
        first.position = Position::BeforeApps;
        assert_eq!(found(&[late, first.clone()]), [("b".to_owned(), "hidden")]);
        first.enabled = false;
        assert_eq!(found(&[first.clone(), second]), []);
        // An editor asks about a rule before it is switched on.
        first.matchers = vec![Matcher::new(Domain, &["co.uk"])];
        assert_eq!(review_one(&[first], "a", LOCAL).len(), 1);
    }

    #[test]
    fn equal_rules_are_told_from_hidden_ones() {
        let first = rule("a", Domain, &["x.com"]);
        let mut second = rule("b", Domain, &["X.com"]);
        let rules = [first.clone(), second.clone()];
        let findings = review(&rules, LOCAL, |_| None);
        let to = Check::Equal {
            to: "a".to_owned(),
            name: "A".to_owned(),
        };
        assert_eq!((&findings[0].check, &findings[0].fix), (&to, &None));
        second.background = true;
        assert_eq!(found(&[first, second]), [("b".to_owned(), "hidden")]);
    }

    #[test]
    fn a_fix_does_what_it_says() {
        let mut late = rule("b", Domain, &["a.x.com"]);
        late.position = Position::AfterApps;
        let text = rule("c", Contains, &["https://y.com"]);
        let mut rules = vec![rule("a", Domain, &["x.com"]), late, text];
        for finding in review(&rules, LOCAL, |_| None) {
            assert!(apply(&mut rules, &finding), "{finding:?}");
        }
        let ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(ids, ["b", "a", "c"]);
        assert_eq!(rules[0].position, Position::BeforeApps);
        assert_eq!(rules[2].matchers[0].values, ["y.com"]);
        assert_eq!(found(&rules), []);
    }

    #[test]
    fn a_destination_that_is_gone_is_reported() {
        let mut rules = vec![rule("a", Domain, &["x.com"])];
        for id in ["b", "c"] {
            let mut rule = rule(id, Domain, &[&format!("{id}.com")]);
            rule.target = Target::app("notes");
            rules.push(rule);
        }
        rules.push(rule("d", Domain, &["d.com"]));
        rules[3].enabled = false;
        let looked = RefCell::new(0);
        let look = |_: &AppId| {
            *looked.borrow_mut() += 1;
            None
        };
        let findings = review(&rules, LOCAL, destinations(&[], look));
        let ids: Vec<&str> = findings.iter().map(|one| one.rule.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(findings[0].check.id(), "no-destination");
        assert_eq!(
            findings[0].check.to_string(),
            "firefox cannot be used: it is not installed. The link opens in the primary browser."
        );
        assert_eq!(*looked.borrow(), 1);
    }

    /// The claims hold for real links: a hidden rule never wins, and a rule
    /// that cannot match matches nothing.
    #[test]
    fn the_matching_agrees_with_the_findings() {
        let values = [
            (Domain, "x.com"),
            (Domain, "a.x.com"),
            (Domain, "x.com:81"),
            (Hostname, "x.com"),
            (Hostname, "www.a.x.com"),
            (Prefix, "x.com"),
            (Prefix, "x.com/a"),
            (Prefix, "https://www.x.com/ab"),
            (Prefix, "a.x.com:81/"),
            (Contains, "x.com"),
            (Regex, "^x"),
            (Regex, "^https://x"),
            (Regex, r"^www\.x\.com"),
        ];
        let links = [
            "https://x.com/",
            "https://www.x.com/abc",
            "http://x.com:81/a",
            "https://a.x.com/ab?u=https://x.com/a",
            "http://www.a.x.com:81/",
            "https://x.com.example/a",
            "https://notx.com/",
            "https://www.com/",
        ];
        let links = links.map(|link| Link::parse(link).unwrap());
        let source = Source::Known(SourceApp {
            id: "mail".into(),
            name: "Mail".to_owned(),
            confidence: Confidence::Certain,
        });
        for (kind, value) in &values {
            for (other_kind, other) in &values {
                let first = rule("a", kind.clone(), &[value]);
                let mut second = rule("b", other_kind.clone(), &[other]);
                second.target = Target::Prompt;
                let list = [first, second];
                let findings = review(&list, LOCAL, |_| None);
                let rules = Rules::compile(&list);
                for link in &links {
                    let subject = Subject::new(link, &source, Channel::Click);
                    let matching: Vec<&str> = rules
                        .matching(&subject, Position::BeforeApps)
                        .map(|(rule, _)| rule.id.as_str())
                        .collect();
                    for finding in &findings {
                        let wins = matching.first() == Some(&finding.rule.as_str());
                        assert!(!wins, "{link} {finding:?}");
                    }
                }
            }
        }
    }
}
