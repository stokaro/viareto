//! The conditions and the exceptions of a rule, as lines of a list in the
//! editor.

use viareto_core::feature::Platform;
use viareto_core::ports::TitleAccess;
use viareto_core::request::{Channel, Key as HeldKey, Keys};
use viareto_core::rules::review::{Check, Finding, Local, Never};
use viareto_core::rules::{About, Join, Matcher, MatcherKind, RuleProblem};
use viareto_core::say;
use viareto_core::settings::Settings;
use viareto_core::target::Extra;
use viareto_ui_model::{Choice, Control, Item, Key, Row, TextField, TextKind, Tone};

use super::editor::sentence;
use super::options::key_name;
use super::place::short;
use crate::work::Seen;

const KIND: &str = "kind";
const VALUE: &str = "value";

/// One line. It stands for a matcher with one value, or with several hosts.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    /// Names the line while the window is open.
    number: usize,
    kind: MatcherKind,
    text: String,
    /// The values that no control has a place for. The user can only remove
    /// them all.
    fixed: Vec<String>,
    extra: Extra,
}

/// The lines for these matchers. `splits` says that a line for each value
/// means the same as all of them in one matcher.
pub fn read(matchers: &[Matcher], splits: bool, numbers: &mut usize) -> Vec<Condition> {
    let mut conditions = Vec::new();
    for matcher in matchers {
        let mut add = |text: String, fixed: Vec<String>| {
            conditions.push(Condition {
                kind: matcher.kind.clone(),
                text,
                fixed,
                extra: matcher.extra.clone(),
                ..Condition::new(numbers)
            });
        };
        if takes_several(&matcher.kind) || matcher.values.len() < 2 {
            add(matcher.values.join(", "), Vec::new());
        } else if splits {
            for value in &matcher.values {
                add(value.clone(), Vec::new());
            }
        } else {
            add(String::new(), matcher.values.clone());
        }
    }
    conditions
}

/// Hosts have no space and no comma, so several fit into one field. The
/// other kinds can have both, or have a control for one value.
fn takes_several(kind: &MatcherKind) -> bool {
    matches!(
        kind,
        MatcherKind::Domain | MatcherKind::Hostname | MatcherKind::Site
    )
}

/// What the conditions of a rule can look at here.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub platform: Platform,
    pub seen: &'a Seen,
    pub local: Local<'a>,
    /// The organization, if there is one.
    pub managed_by: Option<&'a str>,
}

impl<'a> Here<'a> {
    pub fn new(settings: &'a Settings, seen: &'a Seen, platform: Platform) -> Here<'a> {
        Here {
            platform,
            seen,
            local: Local {
                taken: settings.held_key(platform),
                no_keys: seen.access.keys_unknown.as_deref(),
                no_titles: match seen.titles {
                    TitleAccess::Never(why) => Some(why),
                    TitleAccess::Open | TitleAccess::Asks(_) => None,
                },
                modes: &settings.modes,
                cleans: settings.links.clean,
            },
            managed_by: settings.managed_by(),
        }
    }

    /// Every key and every two of them, without the one that is taken.
    fn key_choices(self) -> Vec<Choice> {
        let keys = HeldKey::ALL.into_iter().filter(|key| {
            *key != self.local.taken && (*key != HeldKey::Fn || self.platform == Platform::Macos)
        });
        let keys: Vec<HeldKey> = keys.collect();
        let one = keys.iter().map(|key| Keys::NONE.with(*key));
        let two = keys.iter().enumerate().flat_map(|(at, first)| {
            let others = keys[at + 1..].iter();
            others.map(|second| Keys::NONE.with(*first).with(*second))
        });
        let all = std::iter::once(Keys::NONE).chain(one).chain(two);
        all.map(|keys| Choice::new(keys.to_string().as_str(), keys_name(keys, self.platform)))
            .collect()
    }

    fn way_choices(self) -> Vec<Choice> {
        let ways = Channel::ALL.into_iter();
        ways.filter(|way| {
            way.exists_on(self.platform) || (*way == Channel::Share && self.seen.windows_share)
        })
        .map(|way| Choice::new(way.key(), way_name(way)))
        .collect()
    }

    /// The list with the held keys or the ways, and this one chosen. A value
    /// that is not offered here is in it, and nobody can choose it again.
    pub fn choice(self, kind: &MatcherKind, chosen: &str) -> Control {
        let mut options = match kind {
            MatcherKind::Keys => self.key_choices(),
            _ => self.way_choices(),
        };
        if options.iter().all(|one| one.key.as_str() != chosen) {
            let mut other = Choice::new(chosen, self.name(kind, chosen));
            other.enabled = false;
            options.push(other);
        }
        Control::Choice {
            options,
            chosen: Some(chosen.into()),
        }
    }

    /// A value as the window names it.
    pub fn name(self, kind: &MatcherKind, value: &str) -> String {
        let name = match kind {
            MatcherKind::Keys => Keys::parse(value).map(|keys| keys_name(keys, self.platform)),
            MatcherKind::Channel => Channel::from_key(value).map(|way| way_name(way).to_owned()),
            _ => None,
        };
        name.unwrap_or_else(|| short(value, 60))
    }
}

/// What the checks say about the lines of one list.
pub struct Doubts<'a> {
    pub problems: &'a [RuleProblem],
    pub findings: &'a [Finding],
    /// The user has tried to save, so empty fields are problems now.
    pub tried: bool,
    pub in_exceptions: bool,
}

impl Doubts<'_> {
    /// What is wrong with the line at this place of the list.
    fn about(&self, index: usize) -> Option<String> {
        let problems = self.problems.iter().filter_map(|problem| match problem {
            RuleProblem::InException(problem) => self.in_exceptions.then_some(&**problem),
            problem => (!self.in_exceptions).then_some(problem),
        });
        let mut words = problems.filter_map(|problem| match problem {
            RuleProblem::NoValue { matcher } if *matcher == index && self.tried => {
                Some(say!("condition-empty"))
            }
            RuleProblem::BadValue { matcher, why, .. } if *matcher == index => {
                Some(sentence(&short(why, 160)))
            }
            RuleProblem::UnknownMatcher { matcher, .. } if *matcher == index => {
                Some(say!("condition-unknown"))
            }
            _ => None,
        });
        // Half of a word is always short, so that waits until the user saves.
        let is_time = |check: &Check| match check {
            Check::OnlyInside
            | Check::CannotMatch(
                Never::Start | Never::TakenKey(_) | Never::Untold(_) | Never::Removed(_),
            )
            | Check::ValueCannotMatch(_) => true,
            Check::PublicSuffix(_) | Check::ShortText(_) => self.tried,
            _ => false,
        };
        words.next().or_else(|| {
            let mut findings = self.findings.iter();
            let finding = findings.find(|finding| {
                finding.place.is_some_and(|place| {
                    place.matcher == index && place.in_exceptions == self.in_exceptions
                }) && is_time(&finding.check)
            })?;
            Some(finding.check.to_string())
        })
    }
}

impl Condition {
    /// A line for a domain, which most rules want.
    pub fn new(numbers: &mut usize) -> Condition {
        *numbers += 1;
        Condition {
            number: *numbers - 1,
            kind: MatcherKind::Domain,
            text: String::new(),
            fixed: Vec::new(),
            extra: Extra::new(),
        }
    }

    pub fn key(&self) -> Key {
        Key::from("matcher").part(&self.number.to_string())
    }

    pub fn about(&self) -> About {
        self.kind.about()
    }

    /// The first of its values.
    pub fn first(&self) -> &str {
        self.fixed.first().map_or(self.text.trim(), String::as_str)
    }

    pub fn matcher(&self) -> Matcher {
        let text = self.text.trim();
        let values = if !self.fixed.is_empty() {
            self.fixed.clone()
        } else if takes_several(&self.kind) {
            text.split(|letter: char| letter.is_whitespace() || [',', ';'].contains(&letter))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        } else if text.is_empty() {
            Vec::new()
        } else if self.kind == MatcherKind::Regex {
            // A space at the end can be meant.
            vec![self.text.clone()]
        } else {
            vec![text.to_owned()]
        };
        Matcher {
            kind: self.kind.clone(),
            values,
            extra: self.extra.clone(),
        }
    }

    /// Takes the text that a check offers.
    pub fn correct(&mut self, text: &str) {
        text.clone_into(&mut self.text);
    }

    /// The user typed into the line. `false` when the control is not in it.
    pub fn typed(&mut self, key: &Key, text: &str) -> bool {
        let is_own = self.key().part(VALUE) == *key;
        if is_own {
            text.clone_into(&mut self.text);
        }
        is_own
    }

    /// The user chose another kind, or a value from a list.
    pub fn choose(&mut self, key: &Key, chosen: &str, here: Here<'_>) -> bool {
        if self.key().part(VALUE) == *key {
            chosen.clone_into(&mut self.text);
            return true;
        }
        if self.key().part(KIND) != *key {
            return false;
        }
        let kind = MatcherKind::from(chosen.to_owned());
        if MatcherKind::KNOWN.contains(&kind) && kind != self.kind {
            let is_text =
                |kind: &MatcherKind| !matches!(kind, MatcherKind::Keys | MatcherKind::Channel);
            if !is_text(&kind) || !is_text(&self.kind) {
                self.text = match kind {
                    // The first one stands for no key.
                    MatcherKind::Keys => here.key_choices().get(1).map(|one| one.key.to_string()),
                    MatcherKind::Channel => Some(Channel::Click.key().to_owned()),
                    _ => None,
                }
                .unwrap_or_default();
            }
            self.fixed = Vec::new();
            self.kind = kind;
        }
        true
    }

    /// The line at this place of the list.
    pub fn item(&self, index: usize, doubts: &Doubts<'_>, here: Here<'_>) -> Item {
        let is_exception = doubts.in_exceptions;
        let number = index + 1;
        let key = self.key();
        let kinds = MatcherKind::KNOWN.iter();
        let kinds = kinds.filter(|kind| **kind == self.kind || here.local.why_not(kind).is_none());
        let mut options: Vec<Choice> = kinds
            .map(|kind| Choice::new(kind.key(), kind_name(kind)))
            .collect();
        let chosen = match &self.kind {
            MatcherKind::Unknown(kind) => {
                let mut unknown = Choice::new("unknown", short(kind, 40));
                unknown.enabled = false;
                options.push(unknown);
                "unknown"
            }
            kind => kind.key(),
        };
        let kind = Row::new(
            key.part(KIND),
            match is_exception {
                true => say!("exception-kind", number = number),
                false => say!("condition-kind", number = number),
            },
            Control::Choice {
                options,
                chosen: Some(chosen.into()),
            },
        );
        let label = match is_exception {
            true => say!("exception-value", number = number),
            false => say!("condition-value", number = number),
        };
        let mut value = Row::new(key.part(VALUE), label, self.value(here));
        value.problem = doubts.about(index);
        let mut item = Item::new(
            key,
            match is_exception {
                true => say!("exception-number", number = number),
                false => say!("condition-number", number = number),
            },
        );
        item.rows = vec![kind, value];
        item
    }

    fn value(&self, here: Here<'_>) -> Control {
        if !self.fixed.is_empty() {
            let names = self.fixed.iter().map(|value| here.name(&self.kind, value));
            return Control::Value {
                text: names.collect::<Vec<_>>().join(&say!("condition-or")),
                tone: Tone::Plain,
                code: false,
            };
        }
        // Another order of the keys means the same.
        match (&self.kind, Keys::parse(&self.text)) {
            (MatcherKind::Keys, Some(keys)) => here.choice(&self.kind, &keys.to_string()),
            (MatcherKind::Keys | MatcherKind::Channel, _) => here.choice(&self.kind, &self.text),
            _ => Control::Text(TextField {
                text: self.text.clone(),
                example: example(&self.kind).to_owned(),
                kind: TextKind::Line,
            }),
        }
    }
}

/// What the kinds of these conditions mean, a line for each.
pub fn explain(conditions: &[Condition], here: Here<'_>) -> Vec<String> {
    let used = MatcherKind::KNOWN.iter().filter(|kind| {
        let mut conditions = conditions.iter();
        conditions.any(|condition| condition.kind == **kind)
    });
    used.map(|kind| match kind {
        MatcherKind::Keys => {
            let key = key_name(here.local.taken, here.platform);
            say!("condition-means-keys", key = key)
        }
        kind => say!(
            "condition-means",
            kind = kind_name(kind),
            text = meaning(kind)
        ),
    })
    .collect()
}

pub fn join_name(join: &Join) -> String {
    match join {
        Join::Each => say!("join-each"),
        Join::All => say!("join-all"),
        Join::Any => say!("join-any"),
        Join::Unknown(_) => say!("join-unknown"),
    }
}

pub fn keys_name(keys: Keys, platform: Platform) -> String {
    let names: Vec<String> = keys.iter().map(|key| key_name(key, platform)).collect();
    if names.is_empty() {
        return say!("keys-none");
    }
    names.join(" + ")
}

pub fn way_name(way: Channel) -> String {
    match way {
        Channel::Click => say!("way-click"),
        Channel::File => say!("way-file"),
        Channel::Handoff => say!("way-handoff"),
        Channel::Airdrop => say!("way-airdrop"),
        Channel::Share => say!("way-share"),
        Channel::Services => say!("way-services"),
        Channel::Clipboard => say!("way-clipboard"),
        Channel::Extension => say!("way-extension"),
        Channel::Page => say!("way-page"),
        Channel::UrlScheme => say!("way-scheme"),
        Channel::Automation => say!("way-automation"),
        Channel::CommandLine => say!("way-command"),
    }
}

fn kind_name(kind: &MatcherKind) -> String {
    match kind {
        MatcherKind::Domain => say!("condition-domain"),
        MatcherKind::Hostname => say!("condition-hostname"),
        MatcherKind::Site => say!("condition-site"),
        MatcherKind::Prefix => say!("condition-prefix"),
        MatcherKind::Contains => say!("condition-contains"),
        MatcherKind::Parameter => say!("condition-parameter"),
        MatcherKind::Regex => say!("condition-regex"),
        MatcherKind::Keys => say!("condition-keys"),
        MatcherKind::Channel => say!("condition-channel"),
        MatcherKind::WindowTitle => say!("condition-title"),
        MatcherKind::Unknown(kind) => kind.clone(),
    }
}

fn example(kind: &MatcherKind) -> String {
    match kind {
        MatcherKind::Domain => say!("condition-domain-example"),
        MatcherKind::Hostname => "www.example.com".to_owned(),
        MatcherKind::Site => say!("condition-site-example"),
        MatcherKind::Prefix => "example.com/docs/".to_owned(),
        MatcherKind::Contains => "/issues/".to_owned(),
        MatcherKind::Parameter => "account=work".to_owned(),
        MatcherKind::Regex => r"example\.com/\d+".to_owned(),
        MatcherKind::WindowTitle => say!("condition-title-example"),
        MatcherKind::Keys | MatcherKind::Channel | MatcherKind::Unknown(_) => String::new(),
    }
}

fn meaning(kind: &MatcherKind) -> String {
    match kind {
        MatcherKind::Domain => {
            say!("condition-domain-means")
        }
        MatcherKind::Hostname => say!("condition-hostname-means"),
        MatcherKind::Prefix => {
            say!("condition-prefix-means")
        }
        MatcherKind::Contains => say!("condition-contains-means"),
        MatcherKind::Site => {
            say!("condition-site-means")
        }
        MatcherKind::Parameter => {
            say!("condition-parameter-means")
        }
        MatcherKind::Regex => {
            say!("condition-regex-means", example = r"example\.com/\d+")
        }
        MatcherKind::Channel => say!("condition-channel-means"),
        MatcherKind::WindowTitle => {
            say!("condition-title-means")
        }
        MatcherKind::Keys | MatcherKind::Unknown(_) => String::new(),
    }
}

/// Which value made the rule match.
pub fn hit(kind: &MatcherKind, value: &str) -> String {
    match kind {
        MatcherKind::Domain => say!("rule-hit-domain", value = value),
        MatcherKind::Hostname => say!("rule-hit-hostname", value = value),
        MatcherKind::Site => say!("rule-hit-site", value = value),
        MatcherKind::Prefix => say!("rule-hit-prefix", value = value),
        MatcherKind::Contains => say!("rule-hit-contains", value = value),
        MatcherKind::Parameter => say!("rule-hit-parameter", value = value),
        MatcherKind::Regex => say!("rule-hit-regex", value = value),
        MatcherKind::Keys => say!("rule-hit-keys", value = value),
        MatcherKind::Channel => say!("rule-hit-channel", value = value),
        MatcherKind::WindowTitle => say!("rule-hit-title", value = value),
        MatcherKind::Unknown(_) => say!("rule-hit-unknown", value = value),
    }
}
