//! The user's rules: which links they match and where they send them.
//!
//! `docs/rules.md` describes the semantics for users. The tests here are its
//! table of cases.

pub mod file;
mod matching;
mod parameter;
pub mod review;

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::link::Link;
use crate::target::{AppId, Extra, Launch, OpenOptions, Target};

use matching::Pattern;
pub use matching::{Hit, Miss, Rules, Subject};

/// What a matcher compares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MatcherKind {
    /// The host, with any or no subdomain.
    Domain,
    /// Exactly the host.
    Hostname,
    /// The name of a site, whatever its ending is.
    Site,
    /// The start of the link.
    Prefix,
    /// Any place in the link.
    Contains,
    /// A parameter in the query, with any value or with a certain one.
    Parameter,
    /// A regular expression.
    Regex,
    /// The modifier keys that the user holds at the click, and no others.
    Keys,
    /// The way the link came.
    Channel,
    /// Text in the title of the window that the user clicked in.
    WindowTitle,
    /// A kind of another version. It never matches.
    Unknown(String),
}

/// What a condition is about, in the order in which a rule is tested.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum About {
    Channel,
    Keys,
    App,
    Title,
    Link,
    Parameter,
}

impl MatcherKind {
    /// The kinds this version knows, in the order an editor offers them.
    pub const KNOWN: [MatcherKind; 10] = [
        MatcherKind::Domain,
        MatcherKind::Hostname,
        MatcherKind::Site,
        MatcherKind::Prefix,
        MatcherKind::Contains,
        MatcherKind::Parameter,
        MatcherKind::Regex,
        MatcherKind::Keys,
        MatcherKind::Channel,
        MatcherKind::WindowTitle,
    ];

    pub fn key(&self) -> &str {
        match self {
            MatcherKind::Domain => "domain",
            MatcherKind::Hostname => "hostname",
            MatcherKind::Site => "site",
            MatcherKind::Prefix => "prefix",
            MatcherKind::Contains => "contains",
            MatcherKind::Parameter => "parameter",
            MatcherKind::Regex => "regex",
            MatcherKind::Keys => "keys",
            MatcherKind::Channel => "channel",
            MatcherKind::WindowTitle => "window-title",
            MatcherKind::Unknown(key) => key,
        }
    }

    pub const fn about(&self) -> About {
        match self {
            MatcherKind::Keys => About::Keys,
            MatcherKind::Channel => About::Channel,
            MatcherKind::WindowTitle => About::Title,
            MatcherKind::Parameter => About::Parameter,
            _ => About::Link,
        }
    }
}

impl From<String> for MatcherKind {
    fn from(key: String) -> MatcherKind {
        MatcherKind::KNOWN
            .into_iter()
            .find(|kind| kind.key() == key)
            .unwrap_or(MatcherKind::Unknown(key))
    }
}

impl Serialize for MatcherKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for MatcherKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<MatcherKind, D::Error> {
        String::deserialize(deserializer).map(MatcherKind::from)
    }
}

/// One condition. It holds when one of its values does.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Matcher {
    #[serde(rename = "type")]
    pub kind: MatcherKind,
    pub values: Vec<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Matcher {
    pub fn new(kind: MatcherKind, values: &[&str]) -> Matcher {
        Matcher {
            kind,
            values: values.iter().map(|&value| value.to_owned()).collect(),
            extra: Extra::new(),
        }
    }
}

/// An app the click must come from.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourceMatch {
    pub app: AppId,
    /// The name the user saw when choosing the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// How the conditions of a rule belong together. The source apps are one
/// condition, because a click comes from one app.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(from = "String", into = "String")]
pub enum Join {
    /// One of the conditions about the link, one of the apps, and one of the
    /// conditions of every other kind that the rule has.
    #[default]
    Each,
    All,
    Any,
    /// A way of another version. The rule never matches.
    Unknown(String),
}

impl Join {
    /// The ways this version knows, in the order an editor offers them.
    pub const KNOWN: [Join; 3] = [Join::Each, Join::All, Join::Any];

    pub fn key(&self) -> &str {
        match self {
            Join::Each => "each",
            Join::All => "all",
            Join::Any => "any",
            Join::Unknown(key) => key,
        }
    }

    fn is_each(&self) -> bool {
        *self == Join::Each
    }
}

impl From<String> for Join {
    fn from(key: String) -> Join {
        Join::KNOWN
            .into_iter()
            .find(|join| join.key() == key)
            .unwrap_or(Join::Unknown(key))
    }
}

impl From<Join> for String {
    fn from(join: Join) -> String {
        join.key().to_owned()
    }
}

/// What a rule leaves out. One condition or app that fits is enough.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Exceptions {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matchers: Vec<Matcher>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceMatch>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Exceptions {
    pub fn is_empty(&self) -> bool {
        *self == Exceptions::default()
    }
}

/// Where a rule stands relative to the built-in rules for desktop apps.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    #[default]
    BeforeApps,
    AfterApps,
}

/// One rule of the user.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(remote = "Self")]
pub struct Rule {
    /// Stays the same when the rule is renamed or moved.
    pub id: String,
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// The organization has made it, see [`crate::managed`]. No file of the
    /// user can say so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub managed: bool,
    #[serde(default, rename = "match", skip_serializing_if = "Join::is_each")]
    pub join: Join,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matchers: Vec<Matcher>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceMatch>,
    /// Also match when the system only guesses the source app.
    #[serde(default, skip_serializing_if = "is_false")]
    pub accept_likely_source: bool,
    #[serde(default, skip_serializing_if = "Exceptions::is_empty")]
    pub except: Exceptions,
    /// The identities of the modes in which it applies. Empty stands for all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<String>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "is_false")]
    pub background: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub new_window: bool,
    /// Show the page in a window without tabs and an address bar.
    #[serde(default, skip_serializing_if = "is_false")]
    pub app_window: bool,
    /// Arguments for the browser.
    #[serde(default, skip_serializing_if = "Launch::is_empty")]
    pub launch: Launch,
    /// No notice says where its links went, unless something fails.
    #[serde(default, skip_serializing_if = "is_false")]
    pub quiet: bool,
    #[serde(default)]
    pub position: Position,
    /// Rewrites the link after the rule matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

fn yes() -> bool {
    true
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_true(value: &bool) -> bool {
    *value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl Serialize for Rule {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Rule::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Rule, D::Error> {
        let mut rule = Rule::deserialize(deserializer)?;
        // The way a link came had a field of its own until December 2026.
        if let Some(Value::String(way)) = rule.extra.remove("channel") {
            let condition = Matcher::new(MatcherKind::Channel, &[&way]);
            rule.matchers.push(condition);
        }
        Ok(rule)
    }
}

impl Rule {
    /// A rule without conditions, to be filled in.
    pub fn new(id: impl Into<String>, name: impl Into<String>, target: Target) -> Rule {
        Rule {
            id: id.into(),
            name: name.into(),
            enabled: true,
            managed: false,
            join: Join::Each,
            matchers: Vec::new(),
            sources: Vec::new(),
            accept_likely_source: false,
            except: Exceptions::default(),
            modes: Vec::new(),
            target,
            background: false,
            new_window: false,
            app_window: false,
            launch: Launch::default(),
            quiet: false,
            position: Position::BeforeApps,
            script: None,
            extra: Extra::new(),
        }
    }

    pub fn applies_in(&self, mode: &str) -> bool {
        self.modes.is_empty() || self.modes.iter().any(|own| own == mode)
    }

    pub fn options(&self) -> OpenOptions {
        OpenOptions {
            background: self.background,
            new_window: self.new_window,
            app_window: self.app_window,
            arguments: self.launch.allowed().to_vec(),
        }
    }

    /// It runs something that came from a file, and the user has not said yes.
    pub fn waits_for_consent(&self) -> bool {
        self.launch.waits_for_consent()
            || matches!(&self.target, Target::Automation(automation) if !automation.confirmed)
    }

    /// Marks what it runs as not confirmed. Returns whether there is something
    /// to confirm.
    pub fn distrust(&mut self) -> bool {
        self.launch.confirmed = false;
        if let Target::Automation(automation) = &mut self.target {
            automation.confirmed = false;
        }
        self.waits_for_consent()
    }

    /// Whether a condition comes from another version of Viareto. Such a rule
    /// never matches here, and is kept for the version that knows it.
    pub fn is_of_another_version(&self) -> bool {
        let mut problems = self.problems().into_iter();
        problems.any(|problem| problem.is_of_another_version())
    }

    /// Everything that is wrong with the rule. An editor and an import refuse
    /// a rule with a problem, so a click never meets one there.
    pub fn problems(&self) -> Vec<RuleProblem> {
        let mut problems = Vec::new();
        if self.name.trim().is_empty() {
            problems.push(RuleProblem::NoName);
        }
        if let Join::Unknown(join) = &self.join {
            problems.push(RuleProblem::UnknownJoin(join.clone()));
        }
        if self.matchers.is_empty() && self.sources.is_empty() {
            problems.push(RuleProblem::NoCondition);
        }
        problems.extend(wrong(&self.matchers));
        let except = wrong(&self.except.matchers).map(Box::new);
        problems.extend(except.map(RuleProblem::InException));
        match &self.target {
            Target::Unknown(_) => problems.push(RuleProblem::UnknownTarget),
            Target::Absent => problems.push(RuleProblem::NoTarget),
            Target::Automation(automation) if automation.run.trim().is_empty() => {
                problems.push(RuleProblem::NoAutomation);
            }
            _ => {}
        }
        problems
    }
}

impl Matcher {
    /// Whether the condition can be used as it is.
    pub fn is_fine(&self) -> bool {
        wrong(std::slice::from_ref(self)).next().is_none()
    }
}

/// What is wrong with these conditions.
fn wrong(matchers: &[Matcher]) -> impl Iterator<Item = RuleProblem> {
    matchers.iter().enumerate().flat_map(|(matcher, stored)| {
        if let MatcherKind::Unknown(kind) = &stored.kind {
            let kind = kind.clone();
            return vec![RuleProblem::UnknownMatcher { matcher, kind }];
        }
        if stored.values.is_empty() {
            return vec![RuleProblem::NoValue { matcher }];
        }
        let values = stored.values.iter().enumerate();
        values
            .filter_map(|(value, text)| {
                let why = Pattern::compile(&stored.kind, text).err()?;
                Some(RuleProblem::BadValue {
                    matcher,
                    value,
                    why,
                })
            })
            .collect()
    })
}

/// An identity that no rule has yet.
pub fn fresh_id(rules: &[Rule]) -> String {
    (1..)
        .map(|number| format!("rule-{number}"))
        .find(|id| rules.iter().all(|rule| rule.id != *id))
        .unwrap_or_default()
}

/// Puts a rule before another one, or at the end.
pub fn move_before(rules: &mut Vec<Rule>, id: &str, before: Option<&str>) {
    let position = |rules: &[Rule], id: &str| rules.iter().position(|rule| rule.id == id);
    if before == Some(id) {
        return;
    }
    let Some(from) = position(rules, id) else {
        return;
    };
    let rule = rules.remove(from);
    let to = before.and_then(|before| position(rules, before));
    rules.insert(to.unwrap_or(rules.len()), rule);
}

/// Puts a rule right above another one, or leaves it where it is when the other
/// one is gone. The rules after the desktop apps come later wherever they are
/// in the list, so the rule takes the other one's position too.
pub fn move_above(rules: &mut Vec<Rule>, id: &str, other: &str) -> bool {
    let find = |id: &str| rules.iter().position(|rule| rule.id == id);
    let (Some(at), Some(there)) = (find(id), find(other)) else {
        return false;
    };
    rules[at].position = rules[there].position;
    move_before(rules, id, Some(other));
    true
}

/// Stores what an editor made of a rule, and returns the rule's identity. A
/// new rule has none yet and goes to the end, and so does one that was
/// deleted in the meantime. The switch and the place in the list are not the
/// editor's, so they stay as they are.
pub fn put(rules: &mut Vec<Rule>, mut rule: Rule) -> String {
    if rule.id.is_empty() {
        rule.id = fresh_id(rules);
    }
    let id = rule.id.clone();
    match rules.iter_mut().find(|stored| stored.id == id) {
        Some(stored) => {
            let runs = matches!(rule.target, Target::Automation(_)) || !rule.launch.is_empty();
            let allowed = stored.waits_for_consent() && runs && !rule.waits_for_consent();
            rule.enabled = stored.enabled || allowed;
            *stored = rule;
        }
        None => rules.push(rule),
    }
    id
}

/// Puts a copy of a rule after it and returns the identity of the copy.
pub fn duplicate(rules: &mut Vec<Rule>, id: &str) -> Option<String> {
    let at = rules.iter().position(|rule| rule.id == id)?;
    let mut copy = rules[at].clone();
    copy.id = fresh_id(rules);
    copy.managed = false;
    copy.name = format!("{} copy", copy.name);
    let id = copy.id.clone();
    rules.insert(at + 1, copy);
    Some(id)
}

/// What a rule made from a choice came to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostRule {
    Added,
    /// The rule from an earlier choice opens the links here now.
    Changed,
    /// A rule does the same already.
    Exists,
}

/// The host that a rule made from a choice names. A leading `www.` is left
/// out, because the rule covers the subdomains.
pub fn host_for_rule(link: &Link) -> Option<&str> {
    let host = link.host().filter(|host| !host.is_empty())?;
    Some(
        host.strip_prefix("www.")
            .filter(|rest| rest.contains('.'))
            .unwrap_or(host),
    )
}

/// The first rule that takes every link of this host in this mode, and says
/// so by its name. A rule after it does not get one, and neither does one
/// after the rule that matched the link.
fn for_host(rules: &[Rule], host: &str, matched: Option<&str>, mode: &str) -> Option<usize> {
    let rank = |at: usize| (rules[at].position == Position::AfterApps, at);
    let last = matched.and_then(|id| rules.iter().position(|rule| rule.id == id));
    let is_for_host = |rule: &Rule| {
        rule.enabled
            && !rule.managed
            && rule.applies_in(mode)
            && takes_every_click(rule)
            && rule.matchers.iter().any(|matcher| {
                matcher.kind == MatcherKind::Domain
                    && matcher
                        .values
                        .iter()
                        .any(|value| value.trim().eq_ignore_ascii_case(host))
            })
    };
    (0..rules.len())
        .filter(|at| last.is_none_or(|last| rank(*at) <= rank(last)))
        .filter(|at| is_for_host(&rules[*at]))
        .min_by_key(|at| rank(*at))
}

/// Where a rule for this host opens its links in this mode. `matched` is the
/// rule that sent the link to the picker: one after it does not get the link.
pub fn opened_by_rule<'a>(
    rules: &'a [Rule],
    host: &str,
    matched: Option<&str>,
    mode: &str,
) -> Option<&'a Target> {
    for_host(rules, host, matched, mode).map(|at| &rules[at].target)
}

/// Whether one condition about the link is all that the rule wants.
fn takes_every_click(rule: &Rule) -> bool {
    let is_enough = match rule.join {
        Join::Each => {
            rule.sources.is_empty()
                && rule
                    .matchers
                    .iter()
                    .all(|matcher| matcher.kind.about() == About::Link)
        }
        Join::All => rule.sources.is_empty() && rule.matchers.len() == 1,
        Join::Any => true,
        Join::Unknown(_) => false,
    };
    is_enough && rule.except.is_empty()
}

/// Adds the rule "always open this host here". It goes before the rule that
/// matched the link and before another one for the host, because the first rule
/// wins. A rule that was made in the same way gets the new destination
/// instead.
pub fn add_for_host(
    rules: &mut Vec<Rule>,
    host: &str,
    target: Target,
    new_window: bool,
    matched: Option<&str>,
    mode: &str,
) -> HostRule {
    let there = for_host(rules, host, matched, mode);
    let does_it = |rule: &Rule| rule.target.is_same(&target) && (rule.new_window || !new_window);
    if there.is_some_and(|at| does_it(&rules[at])) {
        return HostRule::Exists;
    }
    let made = |target, new_window| {
        let mut rule = Rule::new("", host, target);
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
        rule.new_window = new_window;
        rule
    };
    let matched = matched.and_then(|id| rules.iter().position(|rule| rule.id == id));
    let first = there.or(matched);
    if let Some(there) = there {
        let rule = &mut rules[there];
        let mut untouched = made(rule.target.clone(), rule.new_window);
        untouched.id.clone_from(&rule.id);
        untouched.position = rule.position;
        if *rule == untouched {
            rule.target = target;
            rule.new_window = new_window;
            return HostRule::Changed;
        }
    }
    let mut rule = made(target, new_window);
    rule.id = fresh_id(rules);
    if let Some(first) = first {
        rule.position = rules[first].position;
    }
    rules.insert(first.unwrap_or(rules.len()), rule);
    HostRule::Added
}

/// Something that keeps a rule from being saved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuleProblem {
    NoName,
    /// A rule without a condition would match every link.
    NoCondition,
    NoValue {
        matcher: usize,
    },
    BadValue {
        matcher: usize,
        value: usize,
        why: String,
    },
    UnknownMatcher {
        matcher: usize,
        kind: String,
    },
    /// The conditions belong together in a way of another version.
    UnknownJoin(String),
    /// A condition of the exceptions has this problem.
    InException(Box<RuleProblem>),
    UnknownTarget,
    /// The rule comes from another system, and nobody has chosen where its
    /// links open on this one.
    NoTarget,
    /// The rule runs an automation and does not say which one.
    NoAutomation,
}

impl RuleProblem {
    /// Whether no link can match. The other problems are about the name and
    /// the destination.
    pub const fn keeps_from_matching(&self) -> bool {
        !matches!(
            self,
            RuleProblem::NoName | RuleProblem::UnknownTarget | RuleProblem::NoAutomation
        )
    }

    /// Whether a condition is from another version. The rule is fine there,
    /// and a later version of this program can use it.
    pub fn is_of_another_version(&self) -> bool {
        match self {
            RuleProblem::UnknownMatcher { .. } | RuleProblem::UnknownJoin(_) => true,
            RuleProblem::InException(problem) => problem.is_of_another_version(),
            _ => false,
        }
    }
}

impl fmt::Display for RuleProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleProblem::NoName => formatter.write_str("the rule has no name"),
            RuleProblem::NoCondition => {
                formatter.write_str("the rule has no condition: add a matcher or a source app")
            }
            RuleProblem::NoValue { matcher } => {
                write!(formatter, "matcher {} has no value", matcher + 1)
            }
            RuleProblem::BadValue {
                matcher,
                value,
                why,
            } => write!(
                formatter,
                "matcher {}, value {}: {why}",
                matcher + 1,
                value + 1
            ),
            RuleProblem::UnknownMatcher { matcher, kind } => write!(
                formatter,
                "matcher {} has the type {kind:?}, which this version does not know",
                matcher + 1
            ),
            RuleProblem::UnknownJoin(join) => write!(
                formatter,
                "the conditions are joined by {join:?}, which this version does not know"
            ),
            RuleProblem::InException(problem) => write!(formatter, "in the exceptions, {problem}"),
            RuleProblem::UnknownTarget => {
                formatter.write_str("this version does not know the rule's destination")
            }
            RuleProblem::NoTarget => {
                formatter.write_str("the rule has no destination on this system yet")
            }
            RuleProblem::NoAutomation => {
                formatter.write_str("the rule does not say which automation it runs")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Availability;
    use crate::request::{Channel, Confidence, Keys, Source, SourceApp};
    use serde_json::json;

    fn unknown() -> Source {
        Source::Unknown("test".to_owned())
    }

    fn from(id: &str, confidence: Confidence) -> Source {
        Source::Known(SourceApp {
            id: id.into(),
            name: id.to_owned(),
            confidence,
        })
    }

    fn rule(matchers: &[(MatcherKind, &[&str])]) -> Rule {
        let mut rule = Rule::new("1", "Test", Target::Prompt);
        rule.matchers = matchers
            .iter()
            .map(|(kind, values)| Matcher::new(kind.clone(), values))
            .collect();
        rule
    }

    fn test(rule: &Rule, link: &str, source: &Source, channel: Channel) -> Result<Hit, Miss> {
        let link = Link::parse(link).unwrap();
        let rules = Rules::compile(std::slice::from_ref(rule));
        let subject = Subject::new(&link, source, channel);
        rules.explain(&subject).next().unwrap().1
    }

    #[test]
    fn a_parameter_comes_on_top_of_the_address() {
        let mut both = rule(&[
            (MatcherKind::Domain, &["x.com"]),
            (MatcherKind::Contains, &["/app"]),
            (MatcherKind::Parameter, &["account=work", "account=team-*"]),
        ]);
        let result = |rule: &Rule, link: &str| test(rule, link, &unknown(), Channel::Click);
        // The address is what the rule is about, so it is what fitted.
        let domain = Ok(Hit::Value {
            matcher: 0,
            value: 0,
        });
        assert_eq!(result(&both, "https://x.com/?account=work"), domain);
        assert_eq!(result(&both, "https://x.com/?b=1&account=team-7"), domain);
        let other = "https://x.com/?account=home";
        assert_eq!(result(&both, other), Err(Miss::Parameter));
        let other = "https://y.com/?account=work";
        assert_eq!(result(&both, other), Err(Miss::Link));
        both.join = Join::All;
        let other = "https://x.com/?account=work";
        assert_eq!(result(&both, other), Err(Miss::Link));
        let alone = rule(&[(MatcherKind::Parameter, &["b", "account=work"])]);
        let second = Hit::Value {
            matcher: 0,
            value: 1,
        };
        assert_eq!(result(&alone, "https://y.com/?account=work"), Ok(second));
    }

    #[test]
    fn a_site_is_a_name_without_its_ending() {
        for (value, wrong) in [
            ("youtube", None),
            ("www.youtube.co.uk", Some("such as youtube")),
            ("bücher.de", Some("such as bücher")),
            ("localhost:3000", Some("without its ending")),
            ("[::1]", Some("without its ending")),
            ("you tube", Some("is not a name")),
        ] {
            let problems = rule(&[(MatcherKind::Site, &[value])]).problems();
            let problem = problems.first().map(ToString::to_string);
            match (wrong, &problem) {
                (None, None) => {}
                (Some(part), Some(text)) => assert!(text.contains(part), "{text}"),
                _ => panic!("{value}: {problem:?}"),
            }
        }
    }

    #[test]
    fn matchers_follow_the_documented_table() {
        use MatcherKind::{Contains, Domain, Hostname, Parameter, Prefix, Regex, Site};
        for (kind, value, link, expected) in [
            // A site has the same name under every ending of a registry.
            (Site, "youtube", "https://youtube.com/watch", true),
            (Site, "youtube", "https://www.youtube.co.uk/", true),
            (Site, "YouTube", "https://m.youtube.de/", true),
            (Site, "youtube", "https://youtube.example.com/", false),
            (Site, "youtube", "https://notyoutube.com/", false),
            (Site, "youtube", "https://youtube.github.io/", false),
            (Site, "youtube", "https://youtube.local/", false),
            (Site, "bücher", "https://shop.xn--bcher-kva.de/", true),
            (Site, "example", "https://example.中国/", true),
            // A parameter can stand anywhere in the query.
            (Parameter, "a", "https://x.com/?b=1&a=2", true),
            (Parameter, "a=2", "https://x.com/?a=1&a=2", true),
            (Parameter, "a=2", "https://x.com/?a=1", false),
            (Parameter, "a=x*", "https://x.com/?a=x%20y", true),
            (Parameter, "a", "https://x.com/a", false),
            // A domain covers itself and everything below it.
            (Domain, "x.com", "https://x.com/", true),
            (Domain, "x.com", "https://blog.x.com/a", true),
            (Domain, "x.com", "https://WWW.X.COM", true),
            (Domain, "x.com", "https://x.com./", true),
            (Domain, "x.com", "http://x.com:8080/", true),
            (Domain, "x.com", "https://notx.com/", false),
            (Domain, "x.com", "https://x.com.evil.example/", false),
            (Domain, "x.com", "https://evil.example/x.com", false),
            (Domain, "x.com", "https://x.com@evil.example/", false),
            (
                Domain,
                "bücher.example",
                "https://xn--bcher-kva.example/",
                true,
            ),
            (
                Domain,
                "xn--bcher-kva.example",
                "https://shop.bücher.example/",
                true,
            ),
            // A hostname is exact, apart from www.
            (Hostname, "x.com", "https://x.com/a", true),
            (Hostname, "x.com", "https://www.x.com/a", true),
            (Hostname, "x.com", "https://blog.x.com/", false),
            (Hostname, "localhost:3000", "http://localhost:3000/", true),
            (Hostname, "localhost:3000", "http://localhost:8080/", false),
            (Hostname, "192.168.0.1", "http://192.168.0.1/admin", true),
            (Hostname, "x.com", "mailto:me@x.com", false),
            // A prefix is compared from the start of the link.
            (Prefix, "x.com/team", "https://x.com/team/a", true),
            (Prefix, "https://www.x.com/team", "http://x.com/Team", true),
            (Prefix, "x.com/team", "https://x.com/teams", true),
            (Prefix, "x.com/team/", "https://x.com/team", false),
            (Prefix, "x.com/team", "https://blog.x.com/team", false),
            // The beginning of a local page is a folder, as the system writes it
            // or as it is in a link.
            (Prefix, "/Users/me/", "file:///Users/me/a.html", true),
            (
                Prefix,
                "/a #1 100%/",
                "file:///a%20%231%20100%25/b.html",
                true,
            ),
            (
                Prefix,
                "/a%20%231",
                "file:///a%20%231%20100%25/b.html",
                true,
            ),
            (Prefix, "/a/Größe?/", "file:///a/Gr%C3%B6%C3%9Fe%3F/b", true),
            (Prefix, "/a/b", "file:///a/c?/a/b", false),
            (Prefix, r"C:\My Pages\", "file:///C:/My%20Pages/a", true),
            (Prefix, "c:/my pages/", "file:///C:/My%20Pages/a", true),
            (
                Prefix,
                "file:///C:/My%20Pages/",
                "file:///C:/My%20Pages/a",
                true,
            ),
            (Prefix, r"C:\My Pages\", "file:///D:/My%20Pages/a", false),
            (Prefix, r"\\nas\#1\", "file://nas/%231/a.html", true),
            (Contains, "#1", "file:///a%20%231/b.html", true),
            (Prefix, "x.com/größe", "https://x.com/gr%C3%B6%C3%9Fe", true),
            // Text can be anywhere.
            (Contains, "docs", "https://x.com/a?tab=docs", true),
            (Contains, "a b", "https://x.com/a%20b", true),
            (Contains, "https", "https://x.com/", false),
            // An expression sees the link without its scheme and www.
            (Regex, r"^x\.com/\d+$", "https://www.x.com/42", true),
            (Regex, r"^x\.com/\d+$", "https://x.com/a42", false),
            (Regex, r"^https", "https://x.com/", false),
            (Regex, r"/A", "https://x.com/a", false),
            (Regex, r"(?i)/A", "https://x.com/a", true),
            (Regex, "^bücher", "https://bücher.example/", true),
        ] {
            let rule = rule(&[(kind.clone(), &[value])]);
            assert_eq!(
                test(&rule, link, &unknown(), Channel::Click).is_ok(),
                expected,
                "{} {value:?} against {link}",
                kind.key()
            );
        }
    }

    #[test]
    fn one_of_the_matchers_and_one_of_their_values_is_enough() {
        let rule = rule(&[
            (MatcherKind::Domain, &["a.example", "b.example"]),
            (MatcherKind::Contains, &["ticket"]),
        ]);
        let hit = |link| test(&rule, link, &unknown(), Channel::Click);
        assert_eq!(
            hit("https://b.example"),
            Ok(Hit::Value {
                matcher: 0,
                value: 1
            })
        );
        assert_eq!(
            hit("https://c.example/ticket"),
            Ok(Hit::Value {
                matcher: 1,
                value: 0
            })
        );
        assert_eq!(hit("https://c.example/"), Err(Miss::Link));
    }

    #[test]
    fn matchers_and_source_apps_must_both_match() {
        let mut both = rule(&[(MatcherKind::Domain, &["x.com"])]);
        both.sources = vec![SourceMatch {
            app: "com.example.mail".into(),
            label: None,
            extra: Extra::new(),
        }];
        let mail = from("com.example.Mail", Confidence::Certain);
        let chat = from("com.example.chat", Confidence::Certain);
        let test_link =
            |rule: &Rule, link, source: &Source| test(rule, link, source, Channel::Click);
        assert!(test_link(&both, "https://x.com", &mail).is_ok());
        assert_eq!(test_link(&both, "https://y.com", &mail), Err(Miss::Link));
        assert_eq!(test_link(&both, "https://x.com", &chat), Err(Miss::Source));
        assert_eq!(
            test_link(&both, "https://x.com", &unknown()),
            Err(Miss::SourceUnknown)
        );

        let mut only_source = both.clone();
        only_source.matchers.clear();
        assert_eq!(
            test_link(&only_source, "https://y.com", &mail),
            Ok(Hit::Origin)
        );
    }

    #[test]
    fn a_guessed_source_matches_only_a_rule_that_accepts_it() {
        let mut rule = Rule::new("1", "Test", Target::Prompt);
        rule.sources = vec![SourceMatch {
            app: "mail".into(),
            label: None,
            extra: Extra::new(),
        }];
        let guess = from("mail", Confidence::Likely);
        assert_eq!(
            test(&rule, "https://x.com", &guess, Channel::Click),
            Err(Miss::SourceLikely)
        );
        rule.accept_likely_source = true;
        assert!(test(&rule, "https://x.com", &guess, Channel::Click).is_ok());
    }

    fn apps(ids: &[&str]) -> Vec<SourceMatch> {
        let app = |id: &&str| SourceMatch {
            app: (*id).into(),
            label: None,
            extra: Extra::new(),
        };
        ids.iter().map(app).collect()
    }

    /// The table in `docs/rules.md`.
    #[test]
    fn conditions_belong_together_as_documented() {
        use MatcherKind::{Contains, Domain, Keys as Held, WindowTitle};
        type Click = (&'static str, &'static str, &'static str, &'static str);
        let clicks: [Click; 9] = [
            // The link, the app, the held keys and the title of the window.
            ("https://x.com/issues/1", "mail", "shift", "Team Acme"),
            ("https://x.com/", "mail", "shift", "Team Acme"),
            ("https://y.com/issues/1", "mail", "shift", "team acme – 3"),
            ("https://y.com/", "mail", "shift", "Team Acme"),
            ("https://x.com/issues/1", "chat", "shift", "Team Acme"),
            ("https://x.com/issues/1", "mail", "none", "Team Acme"),
            ("https://x.com/issues/1", "mail", "shift+alt", "Team Acme"),
            ("https://x.com/issues/1", "mail", "shift", "Home"),
            ("https://y.com/", "chat", "none", "Home"),
        ];
        let mut rule = rule(&[
            (Domain, &["x.com"]),
            (Contains, &["/issues/"]),
            (Held, &["shift", "control"]),
            (WindowTitle, &["Acme"]),
        ]);
        rule.sources = apps(&["mail"]);
        let mut result = |join: Join, (link, app, keys, title): Click| {
            rule.join = join;
            let link = Link::parse(link).unwrap();
            let source = from(app, Confidence::Certain);
            let rules = Rules::compile(std::slice::from_ref(&rule));
            let subject = Subject::new(&link, &source, Channel::Click)
                .with_keys(Availability::Available(Keys::parse(keys).unwrap()))
                .with_title(Availability::Available(title.to_owned()));
            let result = rules.explain(&subject).next().unwrap().1;
            result.err()
        };
        let each = [
            None,
            None,
            None,
            Some(Miss::Link),
            Some(Miss::Source),
            Some(Miss::Keys),
            Some(Miss::Keys),
            Some(Miss::Title),
            Some(Miss::Keys),
        ];
        let all = [
            None,
            Some(Miss::Link),
            Some(Miss::Link),
            Some(Miss::Link),
            Some(Miss::Source),
            Some(Miss::Keys),
            Some(Miss::Keys),
            Some(Miss::Title),
            Some(Miss::Keys),
        ];
        let any = [
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(Miss::Nothing),
        ];
        for (join, wanted) in [(Join::Each, each), (Join::All, all), (Join::Any, any)] {
            for (click, miss) in clicks.into_iter().zip(wanted) {
                assert_eq!(result(join.clone(), click), miss, "{join:?} {click:?}");
            }
        }
    }

    #[test]
    fn an_exception_takes_a_click_out() {
        use MatcherKind::{Channel as Way, Domain, Prefix};
        let mut rule = rule(&[(Domain, &["x.com"])]);
        rule.except.matchers = vec![
            Matcher::new(Prefix, &["x.com/private/", "x.com/admin/"]),
            Matcher::new(Way, &["share", "airdrop"]),
        ];
        rule.except.sources = apps(&["chat"]);
        let mail = from("mail", Confidence::Certain);
        let chat = from("chat", Confidence::Certain);
        let guess = from("chat", Confidence::Likely);
        let page = "https://x.com/";
        for join in Join::KNOWN {
            rule.join = join;
            for (link, source, way, fits) in [
                (page, &mail, Channel::Click, true),
                (page, &unknown(), Channel::Click, true),
                ("https://x.com/admin/a", &mail, Channel::Click, false),
                (page, &mail, Channel::Airdrop, false),
                (page, &chat, Channel::Click, false),
                // A guess counts here as little as in the conditions.
                (page, &guess, Channel::Click, true),
            ] {
                let result = test(&rule, link, source, way);
                let wanted = if fits { None } else { Some(Miss::Exception) };
                assert_eq!(result.err(), wanted, "{link} {source:?} {way:?}");
            }
        }
        rule.accept_likely_source = true;
        assert!(test(&rule, page, &guess, Channel::Click).is_err());
        // An exception alone is no condition.
        rule.matchers.clear();
        assert_eq!(rule.problems(), [RuleProblem::NoCondition]);
    }

    #[test]
    fn what_nobody_knows_fits_no_condition() {
        let link = Link::parse("https://x.com/").unwrap();
        let source = unknown();
        let subject = Subject::new(&link, &source, Channel::Click)
            .with_keys(Availability::unavailable("Wayland"))
            .with_title(Availability::unavailable("GNOME"));
        for (kind, value, miss) in [
            (
                MatcherKind::Keys,
                "none",
                Miss::KeysUnknown("Wayland".into()),
            ),
            (
                MatcherKind::WindowTitle,
                "a",
                Miss::TitleUnknown("GNOME".into()),
            ),
        ] {
            let mut rule = rule(&[(kind.clone(), &[value])]);
            let rules = Rules::compile(std::slice::from_ref(&rule));
            assert_eq!(rules.explain(&subject).next().unwrap().1, Err(miss));
            assert_eq!(
                rules.look_at(About::Title),
                kind == MatcherKind::WindowTitle
            );
            // It is no exception either.
            rule.except.matchers = std::mem::take(&mut rule.matchers);
            rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["x.com"])];
            let rules = Rules::compile(std::slice::from_ref(&rule));
            assert!(rules.explain(&subject).next().unwrap().1.is_ok());
            assert_eq!(
                rules.look_at(About::Title),
                kind == MatcherKind::WindowTitle
            );
            rule.enabled = false;
            assert!(!Rules::compile(&[rule]).look_at(About::Title));
        }
    }

    #[test]
    fn the_way_a_link_came_is_a_condition() {
        let ways = rule(&[(MatcherKind::Channel, &["airdrop", "handoff"])]);
        assert_eq!(ways.problems(), []);
        let page = "https://x.com";
        let hit = Hit::Value {
            matcher: 0,
            value: 1,
        };
        assert_eq!(test(&ways, page, &unknown(), Channel::Handoff), Ok(hit));
        assert_eq!(
            test(&ways, page, &unknown(), Channel::Click),
            Err(Miss::Channel)
        );
        // This is how it was stored before.
        let stored = json!({
            "id": "1",
            "name": "Old",
            "matchers": [{ "type": "domain", "values": ["x.com"] }],
            "channel": "airdrop",
            "target": { "type": "prompt" },
        });
        let old: Rule = serde_json::from_value(stored).unwrap();
        assert!(test(&old, page, &unknown(), Channel::Airdrop).is_ok());
        assert!(test(&old, page, &unknown(), Channel::Click).is_err());
        let written = serde_json::to_value(&old).unwrap();
        assert_eq!(written.get("channel"), None);
        assert_eq!(serde_json::from_value::<Rule>(written).unwrap(), old);
    }

    #[test]
    fn a_value_of_the_new_conditions_is_checked() {
        for (kind, value, is_fine) in [
            (MatcherKind::Keys, "alt + shift", true),
            (MatcherKind::Keys, "none", true),
            (MatcherKind::Keys, "hyper", false),
            (MatcherKind::Channel, "url-scheme", true),
            (MatcherKind::Channel, "pigeon", false),
            (MatcherKind::WindowTitle, "a", true),
            (MatcherKind::WindowTitle, " ", false),
        ] {
            let mut rule = rule(&[(kind.clone(), &[value])]);
            assert_eq!(rule.problems().is_empty(), is_fine, "{kind:?} {value}");
            rule.except.matchers = rule.matchers.clone();
            rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["x.com"])];
            let problems = rule.problems();
            assert_eq!(problems.is_empty(), is_fine, "{kind:?} {value}");
            // Without the exception the rule would take links that the user
            // left out.
            let result = test(&rule, "https://x.com", &unknown(), Channel::File);
            let is_broken = matches!(result, Err(Miss::Broken(_)));
            assert_eq!(is_broken, !is_fine, "{kind:?} {value}");
        }
    }

    #[test]
    fn a_rule_with_a_problem_is_refused_and_never_matches() {
        let bad = rule(&[(MatcherKind::Regex, &["a", "("])]);
        assert!(matches!(
            bad.problems().as_slice(),
            [RuleProblem::BadValue {
                matcher: 0,
                value: 1,
                ..
            }]
        ));
        assert!(matches!(
            test(&bad, "https://a.example", &unknown(), Channel::Click),
            Err(Miss::Broken(_))
        ));

        let empty = Rule::new("1", " ", Target::Prompt);
        assert_eq!(
            empty.problems(),
            [RuleProblem::NoName, RuleProblem::NoCondition]
        );
        assert!(matches!(
            test(&empty, "https://a.example", &unknown(), Channel::Click),
            Err(Miss::Broken(_))
        ));

        assert_eq!(
            rule(&[(MatcherKind::Domain, &[])]).problems(),
            [RuleProblem::NoValue { matcher: 0 }]
        );
        assert!(matches!(
            rule(&[(MatcherKind::Domain, &["a b"])])
                .problems()
                .as_slice(),
            [RuleProblem::BadValue { .. }]
        ));
    }

    #[test]
    fn a_condition_of_another_version_is_kept_and_switches_the_rule_off() {
        let stored = json!({
            "id": "1",
            "name": "Later",
            "matchers": [{ "type": "moon-phase", "values": ["full"], "tolerance": 2 }],
            "target": { "type": "prompt" },
            "position": "before-apps",
            "color": "red",
        });
        let fine = json!([{ "type": "domain", "values": ["a.example"] }]);
        let mut joined = stored.clone();
        joined["matchers"] = fine.clone();
        joined["match"] = json!("most");
        let mut except = stored.clone();
        except["except"] = json!({ "matchers": stored["matchers"], "since": 3 });
        except["matchers"] = fine;
        for stored in [stored, joined, except] {
            let rule: Rule = serde_json::from_value(stored.clone()).unwrap();
            assert_eq!(serde_json::to_value(&rule).unwrap(), stored);
            assert!(matches!(
                test(&rule, "https://a.example", &unknown(), Channel::Click),
                Err(Miss::Broken(_))
            ));
        }
    }

    #[test]
    fn rules_match_in_the_users_order_at_each_position() {
        let mut rules = Vec::new();
        for (id, position) in [
            ("late", Position::AfterApps),
            ("first", Position::BeforeApps),
            ("second", Position::BeforeApps),
        ] {
            let mut rule = rule(&[(MatcherKind::Domain, &["x.com"])]);
            rule.id = id.to_owned();
            rule.position = position;
            rules.push(rule);
        }
        let mut off = rules[1].clone();
        off.id = "off".to_owned();
        off.enabled = false;
        rules.insert(0, off);
        let rules = Rules::compile(&rules);
        let link = Link::parse("https://x.com").unwrap();
        let source = unknown();
        let subject = Subject::new(&link, &source, Channel::Click);
        let at = |position| -> Vec<&str> {
            rules
                .matching(&subject, position)
                .map(|(rule, _)| rule.id.as_str())
                .collect()
        };
        assert_eq!(at(Position::BeforeApps), ["first", "second"]);
        assert_eq!(at(Position::AfterApps), ["late"]);
    }

    #[test]
    fn a_rule_from_a_choice_wins_over_the_rule_that_asked() {
        let link = Link::parse("https://www.docs.example/page").unwrap();
        let host = host_for_rule(&link).unwrap();
        assert_eq!(host, "docs.example");
        let mut ask = Rule::new("rule-1", "Ask", Target::Prompt);
        ask.matchers = vec![Matcher::new(MatcherKind::Contains, &["example"])];
        let mut rules = vec![Rule::new("other", "Other", Target::browser("safari")), ask];
        let firefox = Target::browser("firefox");

        let home = "default";
        let added = add_for_host(
            &mut rules,
            host,
            firefox.clone(),
            false,
            Some("rule-1"),
            home,
        );
        assert_eq!(added, HostRule::Added);
        let ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(ids, ["other", "rule-2", "rule-1"]);
        assert!(rules[1].problems().is_empty());

        let again = add_for_host(&mut rules, host, firefox, false, Some("rule-1"), home);
        assert_eq!((again, rules.len()), (HostRule::Exists, 3));
        // Another choice changes the rule, also when it did not match the link.
        let safari = Target::browser("safari");
        let changed = add_for_host(&mut rules, host, safari.clone(), false, None, home);
        assert_eq!((changed, rules.len()), (HostRule::Changed, 3));
        // So does the wish for a window of its own, but not the other way.
        for (new_window, expected) in [
            (true, HostRule::Changed),
            (true, HostRule::Exists),
            (false, HostRule::Exists),
        ] {
            let result = add_for_host(&mut rules, host, safari.clone(), new_window, None, home);
            assert_eq!((result, rules.len()), (expected, 3));
        }
        assert_eq!(opened_by_rule(&rules, host, None, home), Some(&safari));
    }

    #[test]
    fn a_rule_from_a_choice_leaves_the_rules_of_the_user_alone() {
        let (firefox, safari) = (Target::browser("firefox"), Target::browser("safari"));
        let mut own = Rule::new("own", "Reading", firefox.clone());
        own.matchers = vec![Matcher::new(
            MatcherKind::Domain,
            &["news.example", "docs.example"],
        )];
        own.position = Position::AfterApps;
        let mut rules = vec![own.clone()];
        let added = add_for_host(
            &mut rules,
            "docs.example",
            safari.clone(),
            false,
            None,
            "default",
        );
        assert_eq!((added, rules.len()), (HostRule::Added, 2));
        assert_eq!(rules[1], own);
        assert_eq!(rules[0].position, Position::AfterApps);
        let opened = |host| opened_by_rule(&rules, host, None, "default");
        assert_eq!(opened("docs.example"), Some(&safari));
        assert_eq!(opened("news.example"), Some(&firefox));
        assert_eq!(opened("other.example"), None);
    }

    #[test]
    fn a_rule_that_never_gets_the_link_does_not_count() {
        let host = "docs.example";
        let firefox = Target::browser("firefox");
        let mut ask = Rule::new("ask", "Ask", Target::Prompt);
        ask.matchers = vec![Matcher::new(MatcherKind::Contains, &["docs"])];
        let mut late = Rule::new("late", host, firefox.clone());
        late.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
        let mut rules = vec![ask, late];
        let of = |rules: &[Rule]| opened_by_rule(rules, host, Some("ask"), "default").cloned();
        assert_eq!(of(&rules), None);
        let added = add_for_host(
            &mut rules,
            host,
            firefox.clone(),
            false,
            Some("ask"),
            "default",
        );
        assert_eq!((added, rules.len()), (HostRule::Added, 3));
        assert_eq!(of(&rules), Some(firefox));

        // A rule that asks about the host gets the answer.
        let mut rules = vec![rules.remove(0)];
        rules[0].target = Target::Prompt;
        let id = rules[0].id.clone();
        let safari = Target::browser("safari");
        let asked = Some(id.as_str());
        let changed = add_for_host(&mut rules, host, safari.clone(), false, asked, "default");
        assert_eq!((changed, rules.len()), (HostRule::Changed, 1));
        assert_eq!(rules[0].target, safari);
    }

    #[test]
    fn a_rule_of_another_mode_does_not_open_the_host_now() {
        let firefox = Target::browser("firefox");
        let mut work = Rule::new("work", "docs.example", firefox.clone());
        work.matchers = vec![Matcher::new(MatcherKind::Domain, &["docs.example"])];
        work.modes = vec!["work".to_owned()];
        let mut rules = vec![work];
        let there = opened_by_rule(&rules, "docs.example", None, "default");
        assert_eq!(there, None);
        let safari = Target::browser("safari");
        let added = add_for_host(
            &mut rules,
            "docs.example",
            safari.clone(),
            false,
            None,
            "default",
        );
        assert_eq!((added, rules.len()), (HostRule::Added, 2));
        let opened = |mode| opened_by_rule(&rules, "docs.example", None, mode);
        assert_eq!(
            (opened("work"), opened("default")),
            (Some(&firefox), Some(&safari))
        );
    }

    #[test]
    fn rules_are_moved_and_copied() {
        let names = |rules: &[Rule]| -> Vec<String> {
            rules.iter().map(|rule| rule.name.clone()).collect()
        };
        let mut rules: Vec<Rule> = ["a", "b", "c"]
            .map(|name| Rule::new(name, name, Target::Prompt))
            .to_vec();
        move_before(&mut rules, "c", Some("a"));
        assert_eq!(names(&rules), ["c", "a", "b"]);
        move_before(&mut rules, "c", None);
        assert_eq!(names(&rules), ["a", "b", "c"]);
        for (id, before) in [("a", Some("a")), ("a", Some("b")), ("gone", None)] {
            move_before(&mut rules, id, before);
            assert_eq!(names(&rules), ["a", "b", "c"]);
        }
        // The other one is gone in the meantime.
        move_before(&mut rules, "a", Some("gone"));
        assert_eq!(names(&rules), ["b", "c", "a"]);

        assert_eq!(duplicate(&mut rules, "b").as_deref(), Some("rule-1"));
        assert_eq!(names(&rules), ["b", "b copy", "c", "a"]);
        assert_eq!(rules[1].id, "rule-1");
        assert_eq!(duplicate(&mut rules, "gone"), None);
    }

    #[test]
    fn an_edited_rule_keeps_its_place_and_its_switch() {
        let mut rules: Vec<Rule> = ["a", "b"]
            .map(|name| Rule::new(name, name, Target::Prompt))
            .to_vec();
        rules[0].enabled = false;
        let edited = Rule::new("a", "changed", Target::browser("firefox"));
        assert_eq!(put(&mut rules, edited), "a");
        assert_eq!(rules[0].name, "changed");
        assert!(!rules[0].enabled);
        let new = Rule::new("", "new", Target::Prompt);
        assert_eq!(put(&mut rules, new), "rule-1");
        // It was deleted while the editor was open.
        let gone = Rule::new("gone", "gone", Target::Prompt);
        assert_eq!(put(&mut rules, gone), "gone");
        let ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "rule-1", "gone"]);
    }

    #[test]
    fn a_rule_from_a_choice_needs_a_host() {
        let host = |text: &str| {
            Link::parse(text)
                .ok()
                .and_then(|link| host_for_rule(&link).map(str::to_owned))
        };
        assert_eq!(host("https://www.com/").as_deref(), Some("www.com"));
        assert_eq!(
            host("https://a.www.example/").as_deref(),
            Some("a.www.example")
        );
        assert_eq!(host("file:///tmp/page.html"), None);
    }
}
