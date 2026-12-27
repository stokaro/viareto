//! How long a link takes against a thousand rules, and how long the checks of
//! that many rules take.
//!
//! `cargo bench -p viareto-core` prints the times. The requirement is a
//! millisecond for a link on the slowest path, where none matches. The rule
//! editor checks the rules after each key, and that may take 50 milliseconds.

use std::hint::black_box;
use std::time::{Duration, Instant};

use viareto_core::link::Link;
use viareto_core::request::{Channel, Key, Source};
use viareto_core::rules::review::{Local, review};
use viareto_core::rules::{Matcher, MatcherKind, Rule, Rules, Subject};
use viareto_core::target::Target;

const RULES: usize = 1000;
const ROUNDS: usize = 2000;
const LIMIT: Duration = Duration::from_millis(1);
const REVIEWS: usize = 100;
const REVIEW_LIMIT: Duration = Duration::from_millis(50);

fn rules(kind: Option<&MatcherKind>) -> Vec<Rule> {
    let kinds = [
        MatcherKind::Domain,
        MatcherKind::Hostname,
        MatcherKind::Site,
        MatcherKind::Parameter,
        MatcherKind::Prefix,
        MatcherKind::Contains,
        MatcherKind::Regex,
    ];
    (0..RULES)
        .map(|number| {
            let kind = kind.unwrap_or(&kinds[number % kinds.len()]);
            let value = match kind {
                MatcherKind::Regex => format!(r"^host{number}\.example/(issues|pull)/\d+$"),
                MatcherKind::Site => format!("host{number}"),
                MatcherKind::Parameter => format!("query{number}=host"),
                _ => format!("host{number}.example"),
            };
            let mut rule = Rule::new(
                number.to_string(),
                format!("Rule {number}"),
                Target::browser("firefox"),
            );
            rule.matchers = vec![Matcher::new(kind.clone(), &[&value])];
            rule
        })
        .collect()
}

/// Prints the times and returns the median.
fn report(what: &str, times: &mut [Duration]) -> Duration {
    times.sort_unstable();
    let (median, slowest) = (times[times.len() / 2], times[times.len() * 99 / 100]);
    println!("{RULES} rules, {what}: median {median:?}, 99th percentile {slowest:?}");
    median
}

fn main() {
    let link = Link::parse(
        "https://www.other.co.uk/a/long/path/with/many/parts?and=a&query=with&several=parameters",
    )
    .expect("a link");
    let source = Source::Unknown("a benchmark".to_owned());
    let mut is_slow = false;
    for (name, kind) in [
        ("mixed", None),
        ("domain", Some(MatcherKind::Domain)),
        ("hostname", Some(MatcherKind::Hostname)),
        ("site", Some(MatcherKind::Site)),
        ("parameter", Some(MatcherKind::Parameter)),
        ("prefix", Some(MatcherKind::Prefix)),
        ("contains", Some(MatcherKind::Contains)),
        ("regex", Some(MatcherKind::Regex)),
    ] {
        let list = rules(kind.as_ref());
        let rules = Rules::compile(&list);
        let mut times: Vec<Duration> = (0..ROUNDS)
            .map(|_| {
                let start = Instant::now();
                let subject = Subject::new(black_box(&link), &source, Channel::Click);
                let matches = rules
                    .explain(&subject)
                    .filter(|(_, result)| result.is_ok())
                    .count();
                assert_eq!(black_box(matches), 0);
                start.elapsed()
            })
            .collect();
        is_slow |= report(&format!("a link, {name}"), &mut times) > LIMIT;

        let local = Local {
            taken: Key::Fn,
            no_keys: None,
            no_titles: None,
            modes: &[],
            cleans: true,
        };
        let mut times: Vec<Duration> = (0..REVIEWS)
            .map(|_| {
                let start = Instant::now();
                assert!(review(black_box(&list), local, |_| None).is_empty());
                start.elapsed()
            })
            .collect();
        is_slow |= report(&format!("the checks, {name}"), &mut times) > REVIEW_LIMIT;
    }
    // Only an optimized build says something about the requirement.
    if is_slow && !cfg!(debug_assertions) {
        eprintln!("slower than {LIMIT:?} for a link or {REVIEW_LIMIT:?} for the checks");
        std::process::exit(1);
    }
}
