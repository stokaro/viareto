//! How long a script holds up a link. The numbers only mean something in a
//! release build: `cargo test --release -p viareto-script --test speed -- --ignored --nocapture`

use std::time::{Duration, Instant, UNIX_EPOCH};

use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::ports::fake::FakeSystem;
use viareto_core::ports::{Ports, Utc};
use viareto_core::request::{Channel, Request};
use viareto_core::route::Router;
use viareto_core::rules::Rules;
use viareto_core::settings::Settings;
use viareto_core::target::Target;
use viareto_script::Scripts;

const SHORT: &str =
    "$.url.host = $.url.host.replace(/^m\\./, 'www.'); $.url.searchParams.delete('ref');";
const LINK: &str = "https://m.example.com/news/1?ref=mail&page=2";

/// The first, the median and the slowest of many decisions about one link.
fn times(script: Option<&str>, arrives_at: &str) -> [Duration; 3] {
    let system = FakeSystem::with_browsers();
    let mut settings = Settings {
        primary: Some(Target::browser("firefox")),
        ..Settings::default()
    };
    settings.links.expand = false;
    settings.links.run_script = script.is_some();
    settings.links.script = script.unwrap_or_default().to_owned();
    let rules = Rules::compile(&settings.rules);
    let now = settings.in_force(UNIX_EPOCH, &Utc);
    let router = Router {
        settings: &settings,
        now: &now,
        rules: &rules,
        ports: Ports {
            scripts: &Scripts,
            ..system.ports()
        },
        platform: Platform::Linux,
        listener: None,
    };
    let request = Request::new(Channel::Click, vec![Link::parse(LINK).expect("a link")]);
    let mut times: Vec<Duration> = (0..200)
        .map(|_| {
            let start = Instant::now();
            let decisions = router.decide(&request);
            let took = start.elapsed();
            assert_eq!(decisions[0].link.as_str(), arrives_at);
            took
        })
        .collect();
    let first = times[0];
    times.sort();
    [first, times[times.len() / 2], times[times.len() - 1]]
}

#[test]
#[ignore = "it measures"]
fn a_short_script_adds_less_than_five_milliseconds() {
    let without = times(None, LINK);
    let with = times(Some(SHORT), "https://www.example.com/news/1?page=2");
    for (what, [first, median, slowest]) in [("without", without), ("with", with)] {
        println!("{what} a script: first {first:.2?}, median {median:.2?}, slowest {slowest:.2?}");
    }
    assert!(with[1] - without[1] < Duration::from_millis(5));
}
