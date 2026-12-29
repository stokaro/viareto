use super::*;
use viareto_core::ports::{Record, ScriptError, ScriptOutput};

fn logging(change: impl FnOnce(&mut Settings)) -> Bench {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("firefox"));
        change(settings);
    });
    bench.press(Surface::TrayMenu, "log", &[]);
    bench
}

/// What happened, and the details.
fn told(bench: &Bench) -> Vec<(String, String)> {
    let lines = bench.cells(Surface::Log).into_iter();
    lines
        .map(|line| (line[1].clone(), line[3].clone()))
        .collect()
}

fn filter(bench: &mut Bench, chosen: &str) {
    let change = Change::Chosen(chosen.into());
    bench.act(Surface::Log, Action::Used("filter".into(), change));
}

#[test]
fn it_shows_each_step_of_a_link_with_the_link_at_that_moment() {
    let mut bench = logging(|settings| {
        let mut rule = Rule::new("wiki", "Work wiki", Target::browser("chrome"));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["wiki.example"])];
        settings.rules = vec![rule];
    });
    bench.click(&["https://wiki.example/start?utm_source=mail"]);
    let lines = bench.cells(Surface::Log);
    assert_eq!(
        lines[0][..3],
        [
            "10:00:00",
            "Received",
            "https://wiki.example/start?utm_source=mail"
        ]
    );
    assert_eq!(lines[1][1..3], ["Cleaned", "https://wiki.example/start"]);
    assert!(lines[1][3].contains("Before: https://wiki.example/start?utm_source=mail"));
    let what: Vec<&str> = lines.iter().map(|line| line[1].as_str()).collect();
    assert_eq!(
        what,
        ["Received", "Cleaned", "Rule matched", "Goes to", "Opened"]
    );
    assert_eq!(lines[2][3], "Work wiki, by domain wiki.example");
    assert_eq!(lines[4][3], "Chrome");
}

#[test]
fn it_records_nothing_while_it_is_closed() {
    let mut bench = logging(|_| {});
    bench.click(&["https://a.example/"]);
    assert!(!told(&bench).is_empty());
    bench.act(Surface::Log, Action::Dismissed);
    assert!(bench.log.is_none());
    bench.hold = true;
    bench.click(&["https://b.example/"]);
    assert!(
        matches!(
            bench.held.as_slice(),
            [.., Job::Route { logged: false, .. }]
        ),
        "{:?}",
        bench.held
    );
    bench.press(Surface::TrayMenu, "log", &[]);
    assert_eq!(told(&bench), []);
    // Nothing of it is in a file.
    let store = bench.app.file.store();
    for record in Record::ALL {
        let content = store.content(record).unwrap_or_default();
        assert!(!content.contains("a.example"), "{content}");
    }
}

#[test]
fn it_is_filtered_searched_and_copied() {
    let mut bench = logging(|settings| {
        settings.links.run_script = true;
        settings.links.script = "missing()".to_owned();
    });
    *bench.system.script.borrow_mut() = Box::new(|_| ScriptOutput {
        link: Err(ScriptError::Threw("missing is not defined".to_owned())),
        console: vec!["hello\tthere".to_owned()],
    });
    bench.click(&["https://a.example/"]);
    filter(&mut bench, "problems");
    assert_eq!(told(&bench).len(), 1);
    assert_eq!(told(&bench)[0].0, "Script skipped");
    filter(&mut bench, "console");
    assert_eq!(told(&bench), [("Console".into(), "hello\tthere".into())]);
    bench.press(Surface::Log, "copy-log", &[]);
    let copied = bench.system.clipboard.borrow().clone();
    assert_eq!(
        copied.as_deref(),
        Some("10:00:00\tConsole\thttps://a.example/\thello there\n")
    );

    filter(&mut bench, "all");
    let typed = Change::Typed("firefox".to_owned());
    bench.act(Surface::Log, Action::Used("search".into(), typed));
    let what: Vec<String> = told(&bench).into_iter().map(|(what, _)| what).collect();
    assert_eq!(what, ["Goes to", "Opened"]);
    let line = bench.line(Surface::Log, 1);
    let copy = Change::Copied(vec![line]);
    bench.act(Surface::Log, Action::Used("events".into(), copy));
    let copied = bench.system.clipboard.borrow().clone().unwrap();
    assert_eq!(copied, "10:00:00\tOpened\thttps://a.example/\tFirefox\n");

    bench.press(Surface::Log, "clear-log", &[]);
    assert_eq!(told(&bench), []);
}

#[test]
fn it_holds_a_limited_number_of_lines() {
    let mut bench = logging(|_| {});
    let each = {
        bench.click(&["https://a.example/0"]);
        told(&bench).len()
    };
    let links = crate::app::log::MOST / each + 5;
    for number in 1..links {
        bench.click(&[&format!("https://a.example/{number}")]);
    }
    let lines = bench.cells(Surface::Log);
    assert_eq!(lines.len(), crate::app::log::MOST);
    assert_ne!(lines[0][2], "https://a.example/0");
    assert_eq!(
        lines.last().unwrap()[2],
        format!("https://a.example/{}", links - 1)
    );
}

#[test]
fn it_says_once_what_it_keeps() {
    let mut bench = logging(|_| {});
    assert_eq!(bench.table(Surface::Log).notes.len(), 1);
    bench.press(Surface::Log, "got-it", &[]);
    assert_eq!(bench.table(Surface::Log).notes, []);
    bench.act(Surface::Log, Action::Dismissed);
    bench.press(Surface::TrayMenu, "log", &[]);
    assert_eq!(bench.table(Surface::Log).notes, []);
}

#[test]
fn a_link_that_nobody_logged_leaves_no_line() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    bench.hold = true;
    bench.click(&["https://a.example/"]);
    bench.press(Surface::TrayMenu, "log", &[]);
    bench.hold = false;
    for job in std::mem::take(&mut bench.held) {
        bench.run(job);
    }
    assert_eq!(bench.opened().len(), 1);
    assert_eq!(told(&bench), []);
}

#[test]
fn shared_web_links_take_the_share_rule_and_each_leaves_one_log_entry() {
    let mut bench = shared_batch("en");
    let links = SHARED;
    assert_eq!(bench.opened(), [to("Chrome", &links)]);
    let lines = bench.cells(Surface::Log);
    let received: Vec<_> = lines.iter().filter(|row| row[1] == "Received").collect();
    assert_eq!(received.len(), links.len());
    for (row, link) in received.iter().zip(links) {
        assert_eq!(row[2], link);
        assert!(row[3].contains("Shared"), "{row:?}");
    }
    bench.click(&[links[0]]);
    assert_eq!(bench.opened().last(), Some(&to("Firefox", &links[..1])));
}
