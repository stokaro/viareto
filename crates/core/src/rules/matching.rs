//! Whether a click fits a rule.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::fmt;

use regex::Regex;

use super::parameter::ParameterPattern;
use super::{About, Join, Matcher, MatcherKind, Position, Rule, RuleProblem, SourceMatch};
use crate::link::{Comparable, HostPattern, Link, TextPattern};
use crate::links::suffix;
use crate::modes::DEFAULT;
use crate::ports::Availability;
use crate::request::{Channel, Confidence, Key, Keys, Source};

/// The largest compiled form of one regular expression. It keeps a pasted
/// expression from taking the memory of the whole application.
const REGEX_SIZE_LIMIT: usize = 1 << 20;

/// A matcher's value, ready to compare.
#[derive(Clone, Debug)]
pub enum Pattern {
    Domain(HostPattern),
    Hostname(HostPattern),
    /// In lowercase ASCII.
    Site(String),
    Prefix(TextPattern),
    Contains(TextPattern),
    Parameter(ParameterPattern),
    Regex(Regex),
    Keys(Keys),
    Channel(Channel),
    /// In small letters.
    Title(String),
}

impl Pattern {
    pub fn compile(kind: &MatcherKind, text: &str) -> Result<Pattern, String> {
        let host =
            || HostPattern::parse(text).ok_or_else(|| format!("{text:?} is not a host name"));
        let empty = || "the text is empty".to_owned();
        match kind {
            MatcherKind::Domain => host().map(Pattern::Domain),
            MatcherKind::Hostname => host().map(Pattern::Hostname),
            MatcherKind::Site => site_name(text).map(Pattern::Site),
            MatcherKind::Prefix => TextPattern::prefix(text)
                .map(Pattern::Prefix)
                .ok_or_else(empty),
            MatcherKind::Contains => TextPattern::any(text)
                .map(Pattern::Contains)
                .ok_or_else(empty),
            MatcherKind::Parameter => ParameterPattern::parse(text).map(Pattern::Parameter),
            MatcherKind::Regex if text.trim().is_empty() => Err(empty()),
            MatcherKind::Regex => regex::RegexBuilder::new(text)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map(Pattern::Regex)
                .map_err(|error| in_words(&error)),
            MatcherKind::Keys => Keys::parse(text).map(Pattern::Keys).ok_or_else(|| {
                let names = Key::ALL.map(Key::key).join(", ");
                format!("{text:?} names no keys: write none, or join {names} with a plus sign")
            }),
            MatcherKind::Channel => Channel::from_key(text)
                .map(Pattern::Channel)
                .ok_or_else(|| format!("no link comes by the way {text:?}")),
            MatcherKind::WindowTitle if text.trim().is_empty() => Err(empty()),
            MatcherKind::WindowTitle => Ok(Pattern::Title(text.trim().to_lowercase())),
            MatcherKind::Unknown(kind) => Err(format!("unknown matcher type {kind:?}")),
        }
    }

    fn matches(&self, subject: &Subject<'_>) -> bool {
        let (link, scheme) = (&subject.link, subject.scheme);
        match self {
            Pattern::Domain(host) => host.is_domain_of(link, scheme),
            Pattern::Hostname(host) => host.is_host_of(link, scheme),
            Pattern::Site(name) => {
                let site = subject.site.get_or_init(|| {
                    let site = link.host().and_then(suffix::site);
                    site.map(str::to_owned)
                });
                site.as_ref() == Some(name)
            }
            Pattern::Parameter(parameter) => parameter.fits(subject.whole),
            Pattern::Prefix(text) => text.starts(link),
            Pattern::Contains(text) => text.occurs(link),
            Pattern::Regex(regex) => {
                regex.is_match(link.ascii())
                    || (link.unicode() != link.ascii() && regex.is_match(link.unicode()))
            }
            Pattern::Keys(keys) => subject.keys == Availability::Available(*keys),
            Pattern::Channel(channel) => subject.channel == *channel,
            Pattern::Title(text) => match &subject.title {
                Availability::Available(title) => title.contains(text.as_str()),
                Availability::Unavailable(_) => false,
            },
        }
    }
}

/// Reads the name of a site, which is one word without an ending.
pub fn site_name(text: &str) -> Result<String, String> {
    let host = HostPattern::parse(text).ok_or_else(|| format!("{text:?} is not a name"))?;
    if host.port().is_some() || host.host().contains(['.', '[']) {
        let name = suffix::site(host.host()).unwrap_or("example");
        return Err(format!(
            "write the name without its ending, such as {}",
            idna::domain_to_unicode(name).0
        ));
    }
    Ok(host.host().to_owned())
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
    whole: &'a Link,
    link: Comparable,
    /// Looked up when the first rule asks for it.
    site: OnceCell<Option<String>>,
    scheme: &'a str,
    source: &'a Source,
    channel: Channel,
    keys: Availability<Keys>,
    /// In small letters.
    title: Availability<String>,
    /// The identity of the mode in force.
    mode: &'a str,
}

impl<'a> Subject<'a> {
    /// A click without a held key, in a window that nobody has looked at and
    /// in the default mode.
    pub fn new(link: &'a Link, source: &'a Source, channel: Channel) -> Subject<'a> {
        Subject {
            whole: link,
            link: Comparable::new(link),
            site: OnceCell::new(),
            scheme: link.url().scheme(),
            source,
            channel,
            keys: Availability::Available(Keys::NONE),
            title: Availability::unavailable("nobody looked at the window"),
            mode: DEFAULT,
        }
    }

    #[must_use]
    pub fn with_keys(self, keys: Availability<Keys>) -> Subject<'a> {
        Subject { keys, ..self }
    }

    #[must_use]
    pub fn in_mode(self, mode: &'a str) -> Subject<'a> {
        Subject { mode, ..self }
    }

    #[must_use]
    pub fn with_title(self, title: Availability<String>) -> Subject<'a> {
        let title = match title {
            Availability::Available(title) => Availability::Available(title.to_lowercase()),
            title @ Availability::Unavailable(_) => title,
        };
        Subject { title, ..self }
    }
}

/// The condition that made a rule match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Hit {
    /// This value of this matcher matched, both counted from zero. When the
    /// rule needs several, it is one about the link if there is one.
    Value { matcher: usize, value: usize },
    /// The rule has no matcher, or none that was needed: its source app fits.
    Origin,
}

/// Why a rule does not match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Miss {
    Disabled,
    /// The rule is for other modes.
    Mode,
    /// The rule has a problem and never matches.
    Broken(String),
    /// The link arrived another way.
    Channel,
    /// None of the matchers fits the link.
    Link,
    /// The link has no such parameter, or another value.
    Parameter,
    /// The click came from another app.
    Source,
    /// The system could not name the source app.
    SourceUnknown,
    /// The system only guesses the source app, and the rule does not accept
    /// that.
    SourceLikely,
    /// The user held other keys, or none.
    Keys,
    KeysUnknown(Cow<'static, str>),
    /// The window has another title.
    Title,
    TitleUnknown(Cow<'static, str>),
    /// One of several different conditions would be enough, and none fits.
    Nothing,
    /// The rule leaves this click out.
    Exception,
}

impl fmt::Display for Miss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Miss::Disabled => formatter.write_str("the rule is switched off"),
            Miss::Mode => formatter.write_str("the rule is for another mode"),
            Miss::Broken(why) => write!(formatter, "the rule cannot be used: {why}"),
            Miss::Channel => formatter.write_str("the link arrived another way"),
            Miss::Link => formatter.write_str("no matcher fits the link"),
            Miss::Parameter => {
                formatter.write_str("the link does not have the parameter with this value")
            }
            Miss::Source => formatter.write_str("the click came from another app"),
            Miss::SourceUnknown => formatter.write_str("the source app is not known"),
            Miss::SourceLikely => {
                formatter.write_str("the source app is a guess, which the rule does not accept")
            }
            Miss::Keys => formatter.write_str("other keys were held"),
            Miss::KeysUnknown(why) => write!(formatter, "the held keys are not known: {why}"),
            Miss::Title => formatter.write_str("the window has another title"),
            Miss::TitleUnknown(why) => {
                write!(formatter, "the title of the window is not known: {why}")
            }
            Miss::Nothing => formatter.write_str("none of the conditions fits"),
            Miss::Exception => formatter.write_str("an exception of the rule fits"),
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
    /// What the rule wants, or the first problem.
    wants: Result<Wants, String>,
}

/// The conditions of a rule. One of each group has to fit, and none of the
/// exceptions.
#[derive(Clone, Debug)]
struct Wants {
    groups: Vec<Vec<Condition>>,
    except: Vec<Condition>,
}

#[derive(Clone, Debug)]
struct Condition {
    about: About,
    /// The place of the matcher, and its values. `None` stands for the apps.
    matcher: Option<(usize, Vec<Pattern>)>,
}

/// The conditions with what each is about, joined as the rule says. One of
/// each group has to fit.
pub fn groups<T>(join: &Join, conditions: Vec<(About, T)>) -> Vec<Vec<(About, T)>> {
    let mut groups: Vec<Vec<(About, T)>> = Vec::new();
    for (about, condition) in conditions {
        let same = match join {
            Join::Any => groups.first_mut(),
            Join::All | Join::Unknown(_) => None,
            Join::Each => groups
                .iter_mut()
                .find(|group| group.iter().any(|(other, _)| *other == about)),
        };
        match same {
            Some(group) => group.push((about, condition)),
            None => groups.push(vec![(about, condition)]),
        }
    }
    groups
}

/// The conditions, with the apps as one of them.
fn conditions(
    matchers: &[Matcher],
    apps: &[SourceMatch],
) -> Result<Vec<(About, Condition)>, String> {
    let mut conditions = Vec::new();
    for (place, matcher) in matchers.iter().enumerate() {
        let values = matcher.values.iter();
        let patterns = values
            .map(|value| Pattern::compile(&matcher.kind, value))
            .collect::<Result<Vec<_>, _>>()?;
        let about = matcher.kind.about();
        let matcher = Some((place, patterns));
        conditions.push((about, Condition { about, matcher }));
    }
    if !apps.is_empty() {
        let (about, matcher) = (About::App, None);
        conditions.push((about, Condition { about, matcher }));
    }
    Ok(conditions)
}

impl Wants {
    fn of(rule: &Rule) -> Result<Wants, String> {
        // Only a problem with a condition keeps a rule from matching. A
        // destination that cannot be used is reported when the rule matches,
        // and the link opens in the fallback.
        let mut problems = rule.problems().into_iter();
        if let Some(problem) = problems.find(RuleProblem::keeps_from_matching) {
            return Err(problem.to_string());
        }
        let bare = |group: Vec<(About, Condition)>| -> Vec<Condition> {
            group.into_iter().map(|(_, condition)| condition).collect()
        };
        let mut groups = groups(&rule.join, conditions(&rule.matchers, &rule.sources)?);
        // What is known at once comes before the link.
        groups.sort_by_key(|group| group.first().map(|(about, _)| *about));
        Ok(Wants {
            groups: groups.into_iter().map(bare).collect(),
            except: bare(conditions(&rule.except.matchers, &rule.except.sources)?),
        })
    }

    fn has(&self, about: About) -> bool {
        let mut all = self.groups.iter().flatten().chain(&self.except);
        all.any(|condition| condition.about == about)
    }
}

impl Condition {
    /// The place of the value that fits, or `None` for an app.
    fn test(
        &self,
        apps: &[SourceMatch],
        accepts_guess: bool,
        subject: &Subject<'_>,
    ) -> Result<Option<(usize, usize)>, Miss> {
        let Some((matcher, patterns)) = &self.matcher else {
            let app = subject.source.app().ok_or(Miss::SourceUnknown)?;
            if !apps.iter().any(|source| source.app == app.id) {
                return Err(Miss::Source);
            }
            if app.confidence == Confidence::Likely && !accepts_guess {
                return Err(Miss::SourceLikely);
            }
            return Ok(None);
        };
        let fits = patterns.iter().position(|pattern| pattern.matches(subject));
        fits.map(|value| Some((*matcher, value))).ok_or_else(|| {
            match (self.about, &subject.keys, &subject.title) {
                (About::Keys, Availability::Unavailable(why), _) => Miss::KeysUnknown(why.clone()),
                (About::Keys, ..) => Miss::Keys,
                (About::Title, _, Availability::Unavailable(why)) => {
                    Miss::TitleUnknown(why.clone())
                }
                (About::Title, ..) => Miss::Title,
                (About::Channel, ..) => Miss::Channel,
                (About::Parameter, ..) => Miss::Parameter,
                (About::App | About::Link, ..) => Miss::Link,
            }
        })
    }
}

impl Rules {
    pub fn compile(rules: &[Rule]) -> Rules {
        let rules = rules
            .iter()
            .map(|rule| Compiled {
                rule: rule.clone(),
                wants: Wants::of(rule),
            })
            .collect();
        Rules { rules }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Whether a rule that is switched on looks at this. A title costs a
    /// question to another app, so nobody reads it without a need.
    pub fn look_at(&self, about: About) -> bool {
        let mut on = self.rules.iter().filter(|compiled| compiled.rule.enabled);
        on.any(|compiled| compiled.wants.as_ref().is_ok_and(|wants| wants.has(about)))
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
        if !rule.applies_in(subject.mode) {
            return Err(Miss::Mode);
        }
        let wants = self
            .wants
            .as_ref()
            .map_err(|problem| Miss::Broken(problem.clone()))?;
        let guess = rule.accept_likely_source;
        let mut hit = Hit::Origin;
        let mut has_link = false;
        for group in &wants.groups {
            let mut why = Miss::Nothing;
            let fits = group.iter().find_map(|condition| {
                let result = condition.test(&rule.sources, guess, subject);
                let about = condition.about;
                result.map_err(|miss| why = miss).ok().map(|it| (about, it))
            });
            match fits {
                // The address says more about a link than its parameters.
                Some((About::Parameter, Some(_))) if has_link => {}
                Some((about, Some((matcher, value)))) => {
                    has_link |= about == About::Link;
                    hit = Hit::Value { matcher, value };
                }
                Some((_, None)) => {}
                // Several kinds have no reason in common.
                None if group.iter().any(|one| one.about != group[0].about) => {
                    return Err(Miss::Nothing);
                }
                None => return Err(why),
            }
        }
        let is_left_out = |condition: &Condition| {
            let apps = &rule.except.sources;
            condition.test(apps, guess, subject).is_ok()
        };
        if wants.except.iter().any(is_left_out) {
            return Err(Miss::Exception);
        }
        Ok(hit)
    }
}
