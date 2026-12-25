//! The user's rules: which links they match and where they send them.
//!
//! `docs/rules.md` describes the semantics for users. The tests here are its
//! table of cases.

pub mod file;
pub mod review;

use std::fmt;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::link::{Comparable, HostPattern, Link, TextPattern};
use crate::request::{Channel, Confidence, Source};
use crate::target::{AppId, Extra, OpenOptions, Target};

/// The largest compiled form of one regular expression. It keeps a pasted
/// expression from taking the memory of the whole application.
const REGEX_SIZE_LIMIT: usize = 1 << 20;

/// What a matcher compares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MatcherKind {
    /// The host, with any or no subdomain.
    Domain,
    /// Exactly the host.
    Hostname,
    /// The start of the link.
    Prefix,
    /// Any place in the link.
    Contains,
    /// A regular expression.
    Regex,
    /// A kind of another version. It never matches.
    Unknown(String),
}

impl MatcherKind {
    /// The kinds this version knows, in the order an editor offers them.
    pub const KNOWN: [MatcherKind; 5] = [
        MatcherKind::Domain,
        MatcherKind::Hostname,
        MatcherKind::Prefix,
        MatcherKind::Contains,
        MatcherKind::Regex,
    ];

    pub fn key(&self) -> &str {
        match self {
            MatcherKind::Domain => "domain",
            MatcherKind::Hostname => "hostname",
            MatcherKind::Prefix => "prefix",
            MatcherKind::Contains => "contains",
            MatcherKind::Regex => "regex",
            MatcherKind::Unknown(key) => key,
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

/// One condition on the link. It holds when one of its values does.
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
pub struct Rule {
    /// Stays the same when the rule is renamed or moved.
    pub id: String,
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matchers: Vec<Matcher>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceMatch>,
    /// Also match when the system only guesses the source app.
    #[serde(default, skip_serializing_if = "is_false")]
    pub accept_likely_source: bool,
    /// The way the link must have arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<Channel>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "is_false")]
    pub background: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub new_window: bool,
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

impl Rule {
    /// A rule without conditions, to be filled in.
    pub fn new(id: impl Into<String>, name: impl Into<String>, target: Target) -> Rule {
        Rule {
            id: id.into(),
            name: name.into(),
            enabled: true,
            matchers: Vec::new(),
            sources: Vec::new(),
            accept_likely_source: false,
            channel: None,
            target,
            background: false,
            new_window: false,
            quiet: false,
            position: Position::BeforeApps,
            script: None,
            extra: Extra::new(),
        }
    }

    pub fn options(&self) -> OpenOptions {
        OpenOptions {
            background: self.background,
            new_window: self.new_window,
        }
    }

    /// It runs something that came from a file, and the user has not said yes.
    pub fn waits_for_consent(&self) -> bool {
        matches!(&self.target, Target::Automation(automation) if !automation.confirmed)
    }

    /// Everything that is wrong with the rule. An editor and an import refuse
    /// a rule with a problem, so a click never meets one there.
    pub fn problems(&self) -> Vec<RuleProblem> {
        let mut problems = Vec::new();
        if self.name.trim().is_empty() {
            problems.push(RuleProblem::NoName);
        }
        if self.matchers.is_empty() && self.sources.is_empty() && self.channel.is_none() {
            problems.push(RuleProblem::NoCondition);
        }
        for (matcher, stored) in self.matchers.iter().enumerate() {
            if let MatcherKind::Unknown(kind) = &stored.kind {
                problems.push(RuleProblem::UnknownMatcher {
                    matcher,
                    kind: kind.clone(),
                });
                continue;
            }
            if stored.values.is_empty() {
                problems.push(RuleProblem::NoValue { matcher });
            }
            for (value, text) in stored.values.iter().enumerate() {
                if let Err(why) = Pattern::compile(&stored.kind, text) {
                    problems.push(RuleProblem::BadValue {
                        matcher,
                        value,
                        why,
                    });
                }
            }
        }
        match &self.target {
            Target::Unknown(_) => problems.push(RuleProblem::UnknownTarget),
            Target::Automation(automation) if automation.run.trim().is_empty() => {
                problems.push(RuleProblem::NoAutomation);
            }
            _ => {}
        }
        problems
    }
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
            let allowed = stored.waits_for_consent()
                && matches!(rule.target, Target::Automation(_))
                && !rule.waits_for_consent();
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
    copy.name = format!("{} copy", copy.name);
    let id = copy.id.clone();
    rules.insert(at + 1, copy);
    Some(id)
}

/// What a rule made from a choice came to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostRule {
    Added,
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

/// Whether a rule for this host and nothing else opens its links there.
pub fn opens_host(rules: &[Rule], host: &str, target: &Target) -> bool {
    rules.iter().any(|rule| {
        rule.enabled
            && rule.sources.is_empty()
            && rule.channel.is_none()
            && rule.target.is_same(target)
            && rule.matchers.iter().any(|matcher| {
                matcher.kind == MatcherKind::Domain
                    && matcher
                        .values
                        .iter()
                        .any(|value| value.trim().eq_ignore_ascii_case(host))
            })
    })
}

/// Adds the rule "always open this host here". It goes before the rule that
/// matched the link, if one did, because that one would win otherwise.
pub fn add_for_host(
    rules: &mut Vec<Rule>,
    host: &str,
    target: Target,
    matched: Option<&str>,
) -> HostRule {
    if opens_host(rules, host, &target) {
        return HostRule::Exists;
    }
    let mut rule = Rule::new(fresh_id(rules), host, target);
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
    let matched = matched.and_then(|id| rules.iter().position(|rule| rule.id == id));
    let at = matched.unwrap_or(rules.len());
    if let Some(matched) = matched {
        rule.position = rules[matched].position;
    }
    rules.insert(at, rule);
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
    UnknownTarget,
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
}

impl RuleProblem {
    /// The matcher and the value that the problem is about, both counted from
    /// zero.
    pub const fn place(&self) -> Option<(usize, usize)> {
        match self {
            RuleProblem::BadValue { matcher, value, .. } => Some((*matcher, *value)),
            RuleProblem::NoValue { matcher } | RuleProblem::UnknownMatcher { matcher, .. } => {
                Some((*matcher, 0))
            }
            _ => None,
        }
    }
}

impl fmt::Display for RuleProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleProblem::NoName => formatter.write_str("the rule has no name"),
            RuleProblem::NoCondition => formatter.write_str(
                "the rule has no condition: add a link matcher, a source app or a channel",
            ),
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
            RuleProblem::UnknownTarget => {
                formatter.write_str("this version does not know the rule's destination")
            }
            RuleProblem::NoAutomation => {
                formatter.write_str("the rule does not say which automation it runs")
            }
        }
    }
}

/// A matcher's value, ready to compare.
#[derive(Clone, Debug)]
enum Pattern {
    Domain(HostPattern),
    Hostname(HostPattern),
    Prefix(TextPattern),
    Contains(TextPattern),
    Regex(Regex),
}

impl Pattern {
    fn compile(kind: &MatcherKind, text: &str) -> Result<Pattern, String> {
        let host =
            || HostPattern::parse(text).ok_or_else(|| format!("{text:?} is not a host name"));
        let empty = || "the text is empty".to_owned();
        match kind {
            MatcherKind::Domain => host().map(Pattern::Domain),
            MatcherKind::Hostname => host().map(Pattern::Hostname),
            MatcherKind::Prefix => TextPattern::prefix(text)
                .map(Pattern::Prefix)
                .ok_or_else(empty),
            MatcherKind::Contains => TextPattern::any(text)
                .map(Pattern::Contains)
                .ok_or_else(empty),
            MatcherKind::Regex if text.trim().is_empty() => Err(empty()),
            MatcherKind::Regex => regex::RegexBuilder::new(text)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map(Pattern::Regex)
                .map_err(|error| in_words(&error)),
            MatcherKind::Unknown(kind) => Err(format!("unknown matcher type {kind:?}")),
        }
    }

    fn matches(&self, link: &Comparable, scheme: &str) -> bool {
        match self {
            Pattern::Domain(host) => host.is_domain_of(link, scheme),
            Pattern::Hostname(host) => host.is_host_of(link, scheme),
            Pattern::Prefix(text) => text.starts(link),
            Pattern::Contains(text) => text.occurs(link),
            Pattern::Regex(regex) => {
                regex.is_match(link.ascii())
                    || (link.unicode() != link.ascii() && regex.is_match(link.unicode()))
            }
        }
    }
}

/// What is wrong with an expression, in one line. The engine draws the
/// expression with a mark below it, which needs a font with fixed widths.
fn in_words(error: &regex::Error) -> String {
    match error {
        regex::Error::CompiledTooBig(_) => "the expression is too large".to_owned(),
        error => {
            let text = error.to_string();
            let last = text.lines().last().unwrap_or_default();
            last.strip_prefix("error: ").unwrap_or(last).to_owned()
        }
    }
}

/// What rules compare.
#[derive(Clone, Debug)]
pub struct Subject<'a> {
    link: Comparable,
    scheme: &'a str,
    source: &'a Source,
    channel: Channel,
}

impl<'a> Subject<'a> {
    pub fn new(link: &'a Link, source: &'a Source, channel: Channel) -> Subject<'a> {
        Subject {
            link: Comparable::new(link),
            scheme: link.url().scheme(),
            source,
            channel,
        }
    }
}

/// The condition that made a rule match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Hit {
    /// This value of this matcher matched, both counted from zero.
    Link { matcher: usize, value: usize },
    /// The rule has no matcher, and its source app or channel fits.
    Origin,
}

/// Why a rule does not match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Miss {
    Disabled,
    /// The rule has a problem and never matches.
    Broken(String),
    /// The link arrived another way.
    Channel,
    /// None of the matchers fits the link.
    Link,
    /// The click came from another app.
    Source,
    /// The system could not name the source app.
    SourceUnknown,
    /// The system only guesses the source app, and the rule does not accept
    /// that.
    SourceLikely,
}

impl fmt::Display for Miss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Miss::Disabled => formatter.write_str("the rule is switched off"),
            Miss::Broken(why) => write!(formatter, "the rule cannot be used: {why}"),
            Miss::Channel => formatter.write_str("the link arrived another way"),
            Miss::Link => formatter.write_str("no matcher fits the link"),
            Miss::Source => formatter.write_str("the click came from another app"),
            Miss::SourceUnknown => formatter.write_str("the source app is not known"),
            Miss::SourceLikely => {
                formatter.write_str("the source app is a guess, which the rule does not accept")
            }
        }
    }
}

/// The user's rules in their order, ready to compare. Compile them when the
/// settings change, not for every click.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    rules: Vec<Compiled>,
}

#[derive(Clone, Debug)]
struct Compiled {
    rule: Rule,
    /// The patterns of each matcher, or the first problem.
    matchers: Result<Vec<Vec<Pattern>>, String>,
}

impl Rules {
    pub fn compile(rules: &[Rule]) -> Rules {
        let rules = rules
            .iter()
            .map(|rule| {
                // Only a problem with a condition keeps a rule from matching.
                // A destination that cannot be used is reported when the rule
                // matches, and the link opens in the fallback.
                let mut problems = rule.problems().into_iter();
                let problem = problems.find(RuleProblem::keeps_from_matching);
                let matchers = match problem {
                    Some(problem) => Err(problem.to_string()),
                    None => rule
                        .matchers
                        .iter()
                        .map(|matcher| {
                            matcher
                                .values
                                .iter()
                                .map(|value| Pattern::compile(&matcher.kind, value))
                                .collect()
                        })
                        .collect(),
                };
                Compiled {
                    rule: rule.clone(),
                    matchers,
                }
            })
            .collect();
        Rules { rules }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Whether each rule matches, in the user's order.
    pub fn explain(
        &self,
        subject: &Subject<'_>,
    ) -> impl Iterator<Item = (&Rule, Result<Hit, Miss>)> {
        self.rules
            .iter()
            .map(move |compiled| (&compiled.rule, compiled.test(subject)))
    }

    /// The rules at this position that match, in the user's order. The first
    /// one wins; a caller goes on to the next only when its destination
    /// cannot be used for this link.
    pub fn matching(
        &self,
        subject: &Subject<'_>,
        position: Position,
    ) -> impl Iterator<Item = (&Rule, Hit)> {
        self.rules
            .iter()
            .filter(move |compiled| compiled.rule.position == position)
            .filter_map(move |compiled| Some((&compiled.rule, compiled.test(subject).ok()?)))
    }
}

impl Compiled {
    fn test(&self, subject: &Subject<'_>) -> Result<Hit, Miss> {
        let rule = &self.rule;
        if !rule.enabled {
            return Err(Miss::Disabled);
        }
        let matchers = self
            .matchers
            .as_ref()
            .map_err(|problem| Miss::Broken(problem.clone()))?;
        if rule
            .channel
            .is_some_and(|channel| channel != subject.channel)
        {
            return Err(Miss::Channel);
        }
        if !rule.sources.is_empty() {
            let app = subject.source.app().ok_or(Miss::SourceUnknown)?;
            if !rule.sources.iter().any(|source| source.app == app.id) {
                return Err(Miss::Source);
            }
            if app.confidence == Confidence::Likely && !rule.accept_likely_source {
                return Err(Miss::SourceLikely);
            }
        }
        if matchers.is_empty() {
            return Ok(Hit::Origin);
        }
        for (matcher, patterns) in matchers.iter().enumerate() {
            let value = patterns
                .iter()
                .position(|pattern| pattern.matches(&subject.link, subject.scheme));
            if let Some(value) = value {
                return Ok(Hit::Link { matcher, value });
            }
        }
        Err(Miss::Link)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::SourceApp;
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
    fn matchers_follow_the_documented_table() {
        use MatcherKind::{Contains, Domain, Hostname, Prefix, Regex};
        for (kind, value, link, expected) in [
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
            Ok(Hit::Link {
                matcher: 0,
                value: 1
            })
        );
        assert_eq!(
            hit("https://c.example/ticket"),
            Ok(Hit::Link {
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

    #[test]
    fn a_channel_is_a_condition_of_its_own() {
        let mut rule = Rule::new("1", "Test", Target::Prompt);
        rule.channel = Some(Channel::Airdrop);
        assert_eq!(rule.problems(), []);
        assert_eq!(
            test(&rule, "https://x.com", &unknown(), Channel::Airdrop),
            Ok(Hit::Origin)
        );
        assert_eq!(
            test(&rule, "https://x.com", &unknown(), Channel::Click),
            Err(Miss::Channel)
        );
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
        let rule: Rule = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(serde_json::to_value(&rule).unwrap(), stored);
        assert!(matches!(
            test(&rule, "https://a.example", &unknown(), Channel::Click),
            Err(Miss::Broken(_))
        ));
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

        let added = add_for_host(&mut rules, host, firefox.clone(), Some("rule-1"));
        assert_eq!(added, HostRule::Added);
        let ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(ids, ["other", "rule-2", "rule-1"]);
        assert!(rules[1].problems().is_empty());

        let again = add_for_host(&mut rules, host, firefox, Some("rule-1"));
        assert_eq!((again, rules.len()), (HostRule::Exists, 3));
        // Another place is another rule, and it has to win as well.
        let safari = Target::browser("safari");
        add_for_host(&mut rules, host, safari.clone(), Some("rule-2"));
        assert_eq!(rules[1].target, safari);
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
