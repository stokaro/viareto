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

use super::{Matcher, MatcherKind, Position, Rule, RuleProblem};
use crate::link::{HostPattern, TextPattern, without_start};
use crate::ports::App;
use crate::request::Channel;
use crate::route::{resolve, unusable};
use crate::target::{AppId, Browser, Target};

/// A shorter text is in many links that have nothing in common.
const SHORT: usize = 4;

/// Something about one rule of a list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    /// The identity of the rule.
    pub rule: String,
    pub check: Check,
    /// The matcher and its value, both counted from zero.
    pub place: Option<(usize, usize)>,
    pub fix: Option<Fix>,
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
        match resolve(&rule.target, browsers, app) {
            Ok(found) => found.notice,
            Err(why) => Some(unusable(&rule.target, &why)),
        }
    }
}

/// The findings about all rules that are switched on, in their order.
/// `missing` says why a destination cannot be used, if that is so.
pub fn review(rules: &[Rule], missing: impl Fn(&Rule) -> Option<String>) -> Vec<Finding> {
    let shapes: Vec<Shape<'_>> = rules.iter().map(Shape::of).collect();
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
pub fn review_one(rules: &[Rule], id: &str) -> Vec<Finding> {
    let Some(at) = rules.iter().position(|rule| rule.id == id) else {
        return Vec::new();
    };
    let shapes: Vec<Shape<'_>> = rules.iter().map(Shape::of).collect();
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
        (Some(Fix::Text(text)), Some((matcher, value))) => {
            let matcher = rules[index].matchers.get_mut(matcher);
            let Some(value) = matcher.and_then(|matcher| matcher.values.get_mut(value)) else {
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
        return vec![finding(check, problem.place(), None)];
    }
    let no_source = |channel: &Channel| {
        let has_none = matches!(
            channel,
            Channel::Airdrop | Channel::Handoff | Channel::Clipboard
        );
        has_none && !rule.sources.is_empty()
    };
    if let Some(channel) = rule.channel.filter(no_source) {
        let check = Check::CannotMatch(Never::NoSource(channel));
        return vec![finding(check, None, None)];
    }
    let has_other = shape.values.iter().any(|value| *value != Value::Never);
    let mut findings = Vec::new();
    let mut values = shape.values.iter();
    for (matcher, stored) in rule.matchers.iter().enumerate() {
        for (value, text) in stored.values.iter().enumerate() {
            let place = Some((matcher, value));
            if values.next() == Some(&Value::Never) {
                let check = match has_other {
                    true => Check::ValueCannotMatch(Never::Start),
                    false => Check::CannotMatch(Never::Start),
                };
                let fix = without_start_in(text).map(Fix::Text);
                findings.push(finding(check, place, fix));
            } else if let Some((check, fix)) = about_text(&stored.kind, text) {
                findings.push(finding(check, place, fix));
            }
        }
    }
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
            let is_shared = host.port().is_none() && is_public_suffix(host.host());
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
        MatcherKind::Hostname | MatcherKind::Regex | MatcherKind::Unknown(_) => None,
    }
}

/// Whether many sites that have nothing to do with each other are probably
/// below this domain. The Public Suffix List knows all such endings, but its license asks
/// for more than this check is worth. These are the ones that people type.
fn is_public_suffix(host: &str) -> bool {
    const GENERIC: [&str; 22] = [
        "app", "biz", "blog", "cloud", "com", "dev", "edu", "gov", "info", "int", "mil", "mobi",
        "name", "net", "online", "org", "page", "pro", "shop", "site", "tech", "xyz",
    ];
    const SECOND: [&str; 11] = [
        "ac", "co", "com", "edu", "gob", "gouv", "gov", "govt", "ltd", "net", "org",
    ];
    // In these countries the names are shorter still.
    const ASIAN: [&str; 4] = ["go", "ne", "or", "re"];
    let is_country =
        |label: &str| label.len() == 2 && label.bytes().all(|b| b.is_ascii_lowercase());
    match host.rsplit_once('.') {
        None => is_country(host) || GENERIC.contains(&host),
        Some((second, "jp" | "kr")) if ASIAN.contains(&second) => true,
        Some((second, country)) => is_country(country) && SECOND.contains(&second),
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
            && shapes[*other].covers(shape)
            && !goes_back(&rules[*other], rule)
    });
    let other = others.min_by_key(|other| order(*other))?;
    let (by, name) = (rules[other].id.clone(), rules[other].name.clone());
    let is_equal = shape.covers(&shapes[other]) && opens_alike(rule, &rules[other]);
    Some(Finding {
        rule: rule.id.clone(),
        fix: (!is_equal).then(|| Fix::MoveAbove(by.clone())),
        check: match is_equal {
            true => Check::Equal { to: by, name },
            false => Check::Hidden { by, name },
        },
        place: None,
    })
}

/// A link never goes back to its sender, so the earlier rule passes over a
/// link from its own destination. A rule for links from there is not hidden.
fn goes_back(earlier: &Rule, rule: &Rule) -> bool {
    let app = match &earlier.target {
        Target::Browser(target) => &target.browser,
        Target::Private(target) | Target::App(target) => &target.app,
        Target::Prompt | Target::Automation(_) | Target::Unknown(_) => return false,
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
    rule: &'a Rule,
    problem: Option<RuleProblem>,
    /// The values of all matchers, one after the other.
    values: Vec<Value<'a>>,
}

#[derive(Debug, Eq, PartialEq)]
enum Value<'a> {
    Domain(HostPattern),
    Hostname(HostPattern),
    /// With the host at its start, when the text has all of it.
    Prefix(TextPattern, Option<HostPattern>),
    /// Two of these are compared only as a text.
    Text(&'a MatcherKind, &'a str),
    Never,
}

impl<'a> Shape<'a> {
    fn of(rule: &'a Rule) -> Shape<'a> {
        let is_empty =
            rule.matchers.is_empty() && rule.sources.is_empty() && rule.channel.is_none();
        let mut problem = is_empty.then_some(RuleProblem::NoCondition);
        let mut values = Vec::new();
        for (index, matcher) in rule.matchers.iter().enumerate() {
            if let Err(wrong) = Value::all(index, matcher, &mut values) {
                problem = problem.or(Some(wrong));
            }
        }
        Shape {
            rule,
            problem,
            values,
        }
    }

    fn can_match(&self) -> bool {
        let is_dead = !self.values.is_empty() && self.values.iter().all(|v| *v == Value::Never);
        self.problem.is_none() && !is_dead
    }

    /// Whether every link of the other rule matches this one too.
    fn covers(&self, other: &Shape<'_>) -> bool {
        let (rule, others) = (self.rule, other.rule);
        if !self.can_match() || rule.channel.is_some_and(|way| others.channel != Some(way)) {
            return false;
        }
        if !rule.sources.is_empty() {
            let has = |app: &AppId| rule.sources.iter().any(|source| source.app == *app);
            let is_unsure = others.accept_likely_source && !rule.accept_likely_source;
            if others.sources.is_empty()
                || is_unsure
                || !others.sources.iter().all(|source| has(&source.app))
            {
                return false;
            }
        }
        if self.values.is_empty() {
            return true;
        }
        let mut wanted = other.values.iter().filter(|value| **value != Value::Never);
        !other.values.is_empty()
            && wanted.all(|value| self.values.iter().any(|own| own.covers(value)))
    }
}

impl<'a> Value<'a> {
    /// Adds the values of a matcher, or says what is wrong with one of them.
    fn all(
        index: usize,
        matcher: &'a Matcher,
        values: &mut Vec<Value<'a>>,
    ) -> Result<(), RuleProblem> {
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
        for (place, text) in matcher.values.iter().enumerate() {
            let value = Value::of(&matcher.kind, text).map_err(|why| RuleProblem::BadValue {
                matcher: index,
                value: place,
                why,
            })?;
            values.push(value);
        }
        Ok(())
    }

    fn of(kind: &'a MatcherKind, text: &'a str) -> Result<Value<'a>, String> {
        let checked = |value| {
            // The rule itself has the words for what is wrong.
            super::Pattern::compile(kind, text).map(|_| value)
        };
        match kind {
            MatcherKind::Domain => HostPattern::parse(text).map(Value::Domain),
            MatcherKind::Hostname => HostPattern::parse(text).map(Value::Hostname),
            MatcherKind::Prefix => TextPattern::prefix(text).map(|text| {
                let site = text.site();
                Value::Prefix(text, site)
            }),
            // Building an engine takes longer than all the other checks. Only
            // a counted repetition can make it too large.
            MatcherKind::Regex if text.contains('{') && checked(Value::Never).is_err() => None,
            MatcherKind::Regex => match regex_syntax::parse(text) {
                Ok(expression) if !text.trim().is_empty() => Some(match wants_start(&expression) {
                    true => Value::Never,
                    false => Value::Text(kind, text),
                }),
                _ => None,
            },
            MatcherKind::Contains if text.trim().is_empty() => None,
            MatcherKind::Contains => Some(Value::Text(kind, text.trim())),
            MatcherKind::Unknown(_) => None,
        }
        .map_or_else(|| checked(Value::Never), Ok)
    }

    /// Whether every link with the other value has this one too.
    fn covers(&self, other: &Value<'_>) -> bool {
        match (self, other) {
            (Value::Domain(own), Value::Domain(other) | Value::Hostname(other)) => {
                own.contains(other)
            }
            (Value::Hostname(own), Value::Hostname(other)) => own.takes_all_of(other),
            (Value::Domain(own), Value::Prefix(_, Some(site))) => own.contains(site),
            (Value::Hostname(own), Value::Prefix(_, Some(site))) => own.takes_all_of(site),
            (Value::Prefix(own, _), Value::Prefix(other, _)) => own.is_start_of(other),
            (Value::Text(kind, own), Value::Text(other_kind, other)) => {
                kind == other_kind && own == other
            }
            _ => false,
        }
    }
}

/// The rules by the text of their conditions. Comparing each rule with each
/// other one takes too long while the user types.
struct Index<'a> {
    values: HashMap<(u8, &'a str), Vec<usize>>,
    /// The rules without a condition for the link.
    others: Vec<usize>,
}

const HOST: u8 = 0;
const PREFIX: u8 = 1;
const TEXT: u8 = 2;

impl<'a> Index<'a> {
    fn of(shapes: &'a [Shape<'_>]) -> Index<'a> {
        let mut values: HashMap<(u8, &str), Vec<usize>> = HashMap::new();
        let mut others = Vec::new();
        for (at, shape) in shapes.iter().enumerate() {
            if shape.values.is_empty() {
                others.push(at);
            }
            for value in &shape.values {
                let key = match value {
                    Value::Domain(host) | Value::Hostname(host) => (HOST, host.host()),
                    Value::Prefix(text, _) => (PREFIX, text.unicode()),
                    Value::Text(_, text) => (TEXT, *text),
                    Value::Never => continue,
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
        // A rule that covers this one covers each of its values.
        let first = shape.values.iter().find(|value| **value != Value::Never);
        let host = match first {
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
            Some(Value::Never) | None => None,
        };
        let mut domain = host.map(HostPattern::host);
        while let Some(host) = domain {
            add(HOST, host);
            domain = host.split_once('.').map(|(_, rest)| rest);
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
    use crate::rules::{Rules, SourceMatch, Subject};
    use MatcherKind::{Contains, Domain, Hostname, Prefix, Regex};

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
        let findings = review(rules, |_| None);
        let findings = findings.into_iter();
        findings
            .map(|finding| (finding.rule, finding.check.id()))
            .collect()
    }

    /// The check of a rule with this value alone, and the text that it offers.
    fn alone(kind: MatcherKind, value: &str) -> Option<(&'static str, Option<String>)> {
        let mut findings = review(&[rule("a", kind, &[value])], |_| None).into_iter();
        let first = findings.next()?;
        assert_eq!(findings.next(), None, "{value}");
        let fix = first.fix.map(|fix| match fix {
            Fix::Text(text) => text,
            Fix::MoveAbove(_) => panic!("{value}"),
        });
        Some((first.check.id(), fix))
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
        both.channel = Some(Channel::Airdrop);
        assert_eq!(found(&[both.clone()]), [("a".to_owned(), "cannot-match")]);
        both.channel = Some(Channel::Click);
        assert_eq!(found(&[both]), []);
    }

    #[test]
    fn a_rule_behind_a_broader_one_is_hidden() {
        type Values = &'static [&'static str];
        let cases: [(MatcherKind, Values, MatcherKind, Values, bool); 25] = [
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
            let findings = review(&[first, second], |_| None);
            let hidden: Vec<&str> = findings.iter().map(|one| one.rule.as_str()).collect();
            let wanted: &[&str] = if is_hidden { &["b"] } else { &[] };
            assert_eq!(hidden, wanted, "{values:?} {others:?}");
        }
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
        handoff.channel = Some(Channel::Handoff);
        assert_eq!(ids(&[all.clone(), handoff.clone()]), ["handoff"]);
        assert_eq!(ids(&[handoff, all.clone()]), [""; 0]);

        // A link from Firefox does not go back there.
        let mut back = from("back", &["firefox"]);
        back.matchers = all.matchers.clone();
        assert_eq!(ids(&[all, back]), [""; 0]);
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
        assert_eq!(review_one(&[first], "a").len(), 1);
    }

    #[test]
    fn equal_rules_are_told_from_hidden_ones() {
        let first = rule("a", Domain, &["x.com"]);
        let mut second = rule("b", Domain, &["X.com"]);
        let rules = [first.clone(), second.clone()];
        let findings = review(&rules, |_| None);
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
        for finding in review(&rules, |_| None) {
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
        let findings = review(&rules, destinations(&[], look));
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
                let findings = review(&list, |_| None);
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
