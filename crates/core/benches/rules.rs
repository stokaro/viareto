//! How long a link takes against a thousand rules.
//!
//! `cargo bench -p viareto-core` prints the times. The requirement is a
//! millisecond for a thousand rules on the slowest path, where none matches.

use std::hint::black_box;
use std::time::{Duration, Instant};

use viareto_core::link::Link;
use viareto_core::request::{Channel, Source};
use viareto_core::rules::{Matcher, MatcherKind, Rule, Rules, Subject};
use viareto_core::target::Target;

const RULES: usize = 1000;
const ROUNDS: usize = 2000;
const LIMIT: Duration = Duration::from_millis(1);

fn rules(kind: Option<&MatcherKind>) -> Rules {
    let kinds = [
        MatcherKind::Domain,
        MatcherKind::Hostname,
        MatcherKind::Prefix,
        MatcherKind::Contains,
        MatcherKind::Regex,
    ];
    let rules: Vec<Rule> = (0..RULES)
        .map(|number| {
            let kind = kind.unwrap_or(&kinds[number % kinds.len()]);
            let value = match kind {
                MatcherKind::Regex => format!(r"^host{number}\.example/(issues|pull)/\d+$"),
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
        .collect();
    Rules::compile(&rules)
}

fn main() {
    let link = Link::parse(
        "https://www.other.example/a/long/path/with/many/parts?and=a&query=with&several=parameters",
    )
    .expect("a link");
    let source = Source::Unknown("a benchmark".to_owned());
    let mut is_slow = false;
    for (name, kind) in [
        ("mixed", None),
        ("domain", Some(MatcherKind::Domain)),
        ("hostname", Some(MatcherKind::Hostname)),
        ("prefix", Some(MatcherKind::Prefix)),
        ("contains", Some(MatcherKind::Contains)),
        ("regex", Some(MatcherKind::Regex)),
    ] {
        let rules = rules(kind.as_ref());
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
        times.sort_unstable();
        let (median, slowest) = (times[ROUNDS / 2], times[ROUNDS * 99 / 100]);
        println!("{RULES} rules, {name}: median {median:?}, 99th percentile {slowest:?}");
        is_slow |= median > LIMIT;
    }
    // Only an optimized build says something about the requirement.
    if is_slow && !cfg!(debug_assertions) {
        eprintln!("slower than {LIMIT:?}");
        std::process::exit(1);
    }
}
