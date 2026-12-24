use super::*;
use viareto_core::catalog::is_built;
use viareto_core::history::MOST;
use viareto_core::ports::Record;

const DAY: Duration = Duration::from_secs(86_400);

fn keeping(change: impl FnOnce(&mut Settings)) -> Bench {
    Bench::new(|settings| {
        settings.primary = Some(Target::browser("firefox"));
        settings.history.keep = true;
        change(settings);
    })
}

fn stored(bench: &Bench) -> Option<String> {
    bench.app.file.store().content(Record::History)
}

/// Links as the window lists them: day, time, link, source, destination.
fn listed(bench: &Bench) -> Vec<Vec<String>> {
    bench.cells(Surface::History)
}

fn click_from(bench: &mut Bench, link: &str) {
    bench.signal(Signal::Arrived(Arrived {
        links: vec![link.to_owned()],
        sender: Sender::App {
            id: "org.example.mail".to_owned(),
            name: "Mail".to_owned(),
            is_certain: true,
        },
        ..Arrived::default()
    }));
}

#[test]
fn nothing_is_written_while_the_option_is_off() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened().len(), 1);
    assert_eq!(stored(&bench), None);

    bench.press(Surface::TrayMenu, "history", &[]);
    assert_eq!(listed(&bench), Vec::<Vec<String>>::new());
    let table = bench.table(Surface::History);
    assert_eq!(table.notes.len(), 1);
    assert!(table.buttons.iter().all(|button| !button.enabled));

    // The window turns it on.
    bench.press(Surface::History, "keep", &[]);
    assert!(bench.app.settings().history.keep);
    assert_eq!(bench.table(Surface::History).notes, []);
    bench.click(&["https://b.example/"]);
    assert_eq!(
        listed(&bench),
        [["Today", "10:00", "https://b.example/", "", "Firefox"]]
    );
}

#[test]
fn the_window_lists_the_links_by_day_with_the_newest_first() {
    let mut bench = keeping(|settings| settings.links.clean = true);
    click_from(&mut bench, "https://a.example/?utm_source=x");
    bench.calendar.pass(DAY);
    bench.press(Surface::TrayMenu, "history", &[]);
    bench.click(&["https://b.example/"]);
    assert_eq!(
        listed(&bench),
        [
            ["Today", "10:00", "https://b.example/", "", "Firefox"],
            [
                "Yesterday",
                "10:00",
                "https://a.example/",
                "Mail",
                "Firefox"
            ],
        ]
    );
    let typed = Change::Typed("MAIL".to_owned());
    bench.act(Surface::History, Action::Used("search".into(), typed));
    assert_eq!(listed(&bench).len(), 1);
    bench.act(Surface::History, Action::Dismissed);
    assert!(bench.history.is_none());
}

#[test]
fn a_link_from_the_picker_is_kept_and_one_in_a_private_window_is_not() {
    let mut bench = keeping(|settings| settings.primary = Some(Target::Prompt));
    bench.click(&["https://a.example/"]);
    assert_eq!(stored(&bench), None);
    bench.choose("browser:firefox");
    bench.click(&["https://b.example/"]);
    bench.choose("browser:firefox/private");
    assert_eq!(bench.opened().len(), 2);
    bench.press(Surface::TrayMenu, "history", &[]);
    let links: Vec<String> = listed(&bench)
        .into_iter()
        .map(|line| line[2].clone())
        .collect();
    assert_eq!(links, ["https://a.example/"]);
}

#[test]
fn a_link_opens_again_the_way_it_came_or_in_another_browser() {
    let mut bench = keeping(|settings| {
        settings.links.clean = true;
        let mut rule = Rule::new("mail", "Mail", Target::browser("chrome"));
        rule.sources = vec![viareto_core::rules::SourceMatch {
            app: "org.example.mail".into(),
            label: None,
            extra: viareto_core::target::Extra::new(),
        }];
        settings.rules = vec![rule];
    });
    click_from(&mut bench, "https://a.example/?utm_source=x");
    bench.press(Surface::TrayMenu, "history", &[]);
    let line = bench.line(Surface::History, 0);
    // A double click. The source of the first time still counts.
    bench.act(
        Surface::History,
        Action::Used("opened".into(), Change::Opened(line)),
    );
    // The click made a new line on top.
    let line = bench.line(Surface::History, 0);
    bench.press(
        Surface::History,
        line.part("open").part("browser:safari").as_str(),
        &[],
    );
    assert_eq!(
        bench.opened(),
        [
            to("Chrome", &["https://a.example/"]),
            to("Chrome", &["https://a.example/"]),
            to("Safari", &["https://a.example/"]),
        ]
    );
    assert_eq!(listed(&bench).len(), 3);
}

#[test]
fn links_are_copied_removed_and_cleared() {
    let mut bench = keeping(|_| {});
    bench.click(&[
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ]);
    bench.press(Surface::TrayMenu, "history", &[]);
    assert_eq!(listed(&bench).len(), 3);
    let two = vec![
        bench.line(Surface::History, 0),
        bench.line(Surface::History, 2),
    ];
    let change = |change: Change| Action::Used("opened".into(), change);
    bench.act(Surface::History, change(Change::Selected(two.clone())));
    bench.press(Surface::History, "copy", &[]);
    let copied = bench.system.clipboard.borrow().clone();
    assert_eq!(
        copied.as_deref(),
        Some("https://c.example/\nhttps://a.example/")
    );

    bench.act(Surface::History, change(Change::Removed(two)));
    assert_eq!(listed(&bench).len(), 1);
    let content = stored(&bench).unwrap();
    assert!(!content.contains("a.example"), "{content}");

    bench.press(Surface::History, "clear", &[]);
    assert!(bench.history.as_ref().unwrap().dialog.is_some());
    assert_eq!(listed(&bench).len(), 1);
    bench.press(Surface::History, "clear-all", &[]);
    assert!(bench.history.as_ref().unwrap().dialog.is_none());
    assert_eq!(listed(&bench).len(), 0);
    assert!(!stored(&bench).unwrap().contains("example"));
}

#[test]
fn turning_the_option_off_asks_about_the_links_that_are_there() {
    let mut bench = keeping(|_| {});
    bench.signal(Signal::Reopened);
    // Without links there is nothing to ask.
    bench.set("keep-history", Change::Switched(false));
    assert!(bench.dialog().is_none());
    bench.set("keep-history", Change::Switched(true));

    bench.click(&["https://a.example/"]);
    bench.set("keep-history", Change::Switched(false));
    assert!(bench.dialog().is_some());
    bench.press(Surface::Settings, "clear-history", &[]);
    assert!(bench.dialog().is_none());
    assert!(!stored(&bench).unwrap().contains("a.example"));
    bench.click(&["https://b.example/"]);
    assert!(!stored(&bench).unwrap().contains("b.example"));
}

#[test]
fn a_history_that_cannot_be_written_never_stops_a_link() {
    let mut bench = keeping(|_| {});
    *bench.app.file.store().refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened().len(), 1);
    assert!(
        bench.told[0].contains("the disk is full"),
        "{:?}",
        bench.told
    );
}

#[test]
fn a_full_history_is_described_in_one_piece() {
    let mut bench = keeping(|_| {});
    for number in 0..MOST + 1 {
        bench.click(&[&format!("https://a.example/{number}")]);
    }
    bench.press(Surface::TrayMenu, "history", &[]);
    assert_eq!(listed(&bench).len(), MOST);
}

#[test]
fn a_column_is_there_only_where_it_can_have_something() {
    for platform in [Platform::Macos, Platform::Linux] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::browser("firefox"));
            settings.history.keep = true;
        });
        bench.click(&["https://a.example/"]);
        bench.press(Surface::TrayMenu, "history", &[]);
        let table = bench.table(Surface::History);
        let has_source = table.columns.iter().any(|column| column.label == "From");
        assert_eq!(has_source, is_built("rules.source-apps", platform));
        let cells = table.groups[0].records[0].cells.len();
        assert_eq!(cells, table.columns.len());
    }
}
