use super::*;
use viareto_core::ports::{Reach, Registered};
use viareto_core::target::ProfilesUnknown;
use viareto_core::trial::Trial;

/// Everything is right on this computer.
fn healthy(system: &FakeSystem) {
    *system.default_browser.borrow_mut() = stands(true, None);
    *system.at_login.borrow_mut() = Availability::Available(AtLogin::On);
}

impl Bench {
    fn examined(platform: Platform, prepare: impl FnOnce(&FakeSystem)) -> Bench {
        let mut bench = Bench::started(platform, true, prepare, |_| {});
        bench.signal(Signal::Reopened);
        bench.turn("diagnostics");
        bench
    }

    fn turn(&mut self, page: &str) {
        self.press(Surface::Settings, page, &[]);
    }

    /// What the page says in this row, and the buttons in it.
    fn finding(&self, key: &str) -> (Tone, String, Vec<String>) {
        match &self.row(key).control {
            Control::Note {
                tone,
                text,
                buttons,
                spoken,
            } => {
                let sign = match tone {
                    Tone::Success => Some("OK"),
                    Tone::Warning => Some("Warning"),
                    Tone::Error => Some("Problem"),
                    _ => None,
                };
                assert_eq!(spoken.as_deref(), sign, "{key}");
                let labels = buttons.iter().map(|button| button.label.clone());
                (*tone, text.clone(), labels.collect())
            }
            other => panic!("{other:?}"),
        }
    }

    fn summary(&self) -> &str {
        &self.row("summary").label
    }

    /// The rows of the first section, where the problems are.
    fn first_rows(&self) -> Vec<&str> {
        let form = form(self.options.as_ref().unwrap());
        let page = form.pages.iter().find(|page| page.key == form.page);
        let rows = page.unwrap().sections[0].rows.iter();
        rows.map(|row| row.key.as_str()).collect()
    }
}

#[test]
fn an_open_examination_follows_the_language_without_sending_a_link() {
    viareto_core::text::english(|| {
        let mut bench = Bench::examined(Platform::Macos, healthy);
        assert!(
            bench
                .finding("check/application")
                .1
                .starts_with("Viareto runs")
        );
        bench.edit_file(|settings| settings.language = Some("ru".into()));
        bench.send(Message::SettingsChanged);
        assert_eq!(bench.summary(), "Проблем не обнаружено");
        let Control::Note { text, .. } = &bench.row("check/application").control else {
            panic!("a finding");
        };
        assert_eq!(text, "Viareto работает и принимает ссылки.");
        assert!(bench.opened().is_empty());
    });
}

#[test]
fn a_page_says_that_everything_is_right() {
    let bench = Bench::examined(Platform::Macos, healthy);
    assert_eq!(bench.summary(), "No problem was found");
    assert_eq!(bench.first_rows(), ["summary"]);
    let (tone, text, buttons) = bench.finding("check/application");
    assert_eq!(tone, Tone::Success);
    assert!(text.starts_with("Viareto runs"), "{text}");
    assert!(buttons.is_empty());
    // The user did not ask, so nobody interrupts the screen reader.
    assert_eq!(bench.said, []);
}

#[test]
fn problems_come_first_with_the_way_out() {
    let mut bench = Bench::examined(Platform::Linux, |system| {
        healthy(system);
        *system.default_browser.borrow_mut() = stands(false, Some("firefox"));
        let gone = Registered::Broken("/opt/viareto is gone".to_owned());
        *system.registered.borrow_mut() = Availability::Available(gone);
        *system.reach.borrow_mut() = Reach::Silent("it does not answer".to_owned());
    });
    assert_eq!(bench.summary(), "3 problems were found");
    assert_eq!(
        bench.first_rows(),
        [
            "summary",
            "check/registration",
            "check/default-browser",
            "check/application"
        ]
    );
    let (tone, text, buttons) = bench.finding("check/registration");
    assert_eq!(tone, Tone::Error);
    assert!(text.contains("/opt/viareto is gone"), "{text}");
    assert_eq!(buttons, ["Make Default…"]);

    // The button does what the one on the first page does.
    *bench.system.registered.borrow_mut() = Availability::Available(Registered::Yes);
    *bench.system.reach.borrow_mut() = Reach::Answers;
    *bench.system.default_browser.borrow_mut() = stands(true, None);
    bench.press(Surface::Settings, "fix/registration", &[]);
    assert_eq!(bench.claims, 1);
    bench.signal(Signal::Claimed(Ok(())));
    assert_eq!(bench.summary(), "No problem was found");
}

#[test]
fn a_second_step_to_the_default_browser_is_on_the_page() {
    let mut bench = Bench::examined(Platform::Linux, |system| {
        healthy(system);
        *system.default_browser.borrow_mut() = stands(false, None);
    });
    bench.press(Surface::Settings, "fix/default-browser", &[]);
    let command = NextStep::Command("xdg-settings set x".to_owned());
    bench.app.jobs += 1;
    bench.send(Message::Done(Outcome::Registered(Ok(command))));
    assert_eq!(
        bench.first_rows(),
        ["summary", "check/default-browser", "fix-command"]
    );
    let (_, text, _) = bench.finding("check/default-browser");
    assert!(text.ends_with("Run the command below in a terminal."));

    bench.press(Surface::Settings, "fix/default-browser", &[]);
    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "the bus is gone".to_owned(),
    ))));
    assert_eq!(bench.first_rows(), ["summary", "check/default-browser"]);
    let problem = bench.row("check/default-browser").problem.as_deref();
    assert_eq!(problem, Some("the bus is gone"));
}

#[test]
fn each_way_out_leads_somewhere() {
    let mut bench = Bench::examined(Platform::Macos, |system| {
        healthy(system);
        *system.at_login.borrow_mut() = Availability::Available(AtLogin::Off);
        for browser in system.browsers.borrow_mut().iter_mut() {
            browser.profiles_unknown = Some(ProfilesUnknown::NotPermitted);
        }
    });
    // The user may want it that way, so it is no problem.
    assert_eq!(bench.first_rows(), ["summary", "check/profiles"]);
    let (tone, _, buttons) = bench.finding("check/login");
    assert_eq!(
        (tone, &*buttons),
        (Tone::Secondary, &["Start at Login".into()][..])
    );
    bench.press(Surface::Settings, "fix/login", &[]);
    let at_login = bench.system.at_login.borrow().clone();
    assert_eq!(at_login, Availability::Available(AtLogin::On));
    assert_eq!(bench.finding("check/login").0, Tone::Success);

    let (_, problem, buttons) = bench.finding("check/profiles");
    assert!(
        problem.contains('ⓘ') && problem.contains("Viareto"),
        "{problem}"
    );
    assert_eq!(buttons, ["Files & Folders…"]);
    bench.press(Surface::Settings, "fix/profiles", &[]);
    assert_eq!(
        bench.system.permissions.get(),
        Some(DataAccess::BrowserProfiles)
    );

    bench.edit_file(|settings| settings.primary = Some(Target::browser("opera")));
    bench.press(Surface::Settings, "check-again", &[]);
    assert_eq!(
        bench.said,
        [(Surface::Settings, "2 problems were found".to_owned())]
    );
    bench.press(Surface::Settings, "fix/browsers", &[]);
    assert_eq!(
        form(bench.options.as_ref().unwrap()).page,
        "browsers".into()
    );

    bench.edit_file(|settings| settings.clipboard.clean = true);
    bench.system.copies_unseen.set(Some("nobody tells"));
    bench.turn("diagnostics");
    bench.press(Surface::Settings, "fix/clipboard", &[]);
    assert_eq!(form(bench.options.as_ref().unwrap()).page, "links".into());
}

#[test]
fn a_test_link_comes_back_and_opens_nothing() {
    let mut bench = Bench::examined(Platform::Macos, healthy);
    *bench.system.source.borrow_mut() = Source::Known(SourceApp {
        id: "viareto".into(),
        name: "Viareto".to_owned(),
        confidence: Confidence::Certain,
    });
    bench.press(Surface::Settings, "send-test-link", &[]);
    let (tone, text, buttons) = bench.finding("test-link");
    assert_eq!(tone, Tone::Success);
    assert!(text.ends_with("it came from Viareto."), "{text}");
    assert_eq!(buttons, ["Send Test Link"]);
    assert_eq!(bench.said, [(Surface::Settings, text)]);
    assert_eq!(bench.opened(), []);

    // Without an answer the page offers what it can.
    *bench.system.default_browser.borrow_mut() = stands(false, Some("firefox"));
    bench.press(Surface::Settings, "send-test-link", &[]);
    let (tone, _, buttons) = bench.finding("test-link");
    assert_eq!(tone, Tone::Error);
    assert_eq!(buttons, ["Make Default…", "Send Test Link"]);
    assert_eq!(bench.first_rows(), ["summary", "check/default-browser"]);
    bench.press(Surface::Settings, "fix/test-link", &[]);
    assert_eq!(bench.claims, 1);

    // The answer is about the default browser of its time.
    *bench.system.default_browser.borrow_mut() = stands(true, None);
    bench.signal(Signal::Claimed(Ok(())));
    assert_eq!(bench.finding("test-link").0, Tone::Secondary);
}

#[test]
fn a_second_press_sends_no_second_link() {
    let mut bench = Bench::examined(Platform::Macos, healthy);
    bench.hold = true;
    for _ in 0..2 {
        bench.press(Surface::Settings, "send-test-link", &[]);
    }
    let sends = |job: &&Job| matches!(job, Job::SendTestLink(_));
    assert_eq!(bench.held.iter().filter(sends).count(), 1);
    assert_eq!(bench.finding("test-link").1, "The link is on its way…");
}

/// The other end of the test, in the application that gets the link.
#[test]
fn an_awaited_test_link_is_taken_out_of_a_click() {
    use viareto_core::ports::Trials as _;

    let mut bench = Bench::new(|_| {});
    let trial = bench.system.begin().unwrap();
    let stranger = Trial::new([9; 16]).link().to_string();
    bench.click(&[trial.link().as_str(), "https://a.example/", &stranger]);
    let places = bench.opened();
    let links: Vec<&String> = places.iter().flat_map(|(_, links)| links).collect();
    // A page can have a link like this one, and then it opens.
    assert_eq!(links, ["https://a.example/", &stranger]);
    assert!(bench.system.wait(&trial, Duration::ZERO).is_some());
}

#[test]
fn an_old_answer_does_not_replace_a_new_one() {
    let mut bench = Bench::examined(Platform::Macos, healthy);
    bench.hold = true;
    bench.press(Surface::Settings, "check-again", &[]);
    let old = bench.held.pop().unwrap();
    let old = bench.outcome(old);
    *bench.system.reach.borrow_mut() = Reach::Silent("it hangs".to_owned());
    bench.press(Surface::Settings, "check-again", &[]);
    let new = bench.held.pop().unwrap();
    let new = bench.outcome(new);
    bench.send(Message::Done(new));
    bench.send(Message::Done(old));
    assert_eq!(bench.summary(), "One problem was found");
}

#[test]
fn only_the_open_page_examines() {
    let mut bench = Bench::started(Platform::Macos, true, healthy, |_| {});
    bench.hold = true;
    bench.signal(Signal::Reopened);
    let examines = |bench: &Bench| {
        let jobs = bench.held.iter();
        jobs.filter(|job| matches!(job, Job::Examine { .. }))
            .count()
    };
    assert_eq!(examines(&bench), 0);
    bench.turn("diagnostics");
    assert_eq!(bench.summary(), "Looking…");
    bench.turn("diagnostics");
    assert_eq!(examines(&bench), 1);
}

#[test]
fn a_report_is_read_before_it_is_copied() {
    let mut bench = Bench::new(|settings| {
        settings.rules = vec![Rule::new("a", "Private Plans", Target::Prompt)];
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("show-report", Change::Pressed(Vec::new()));
    let Some(Dialog::Sheet(sheet)) = bench.dialog() else {
        panic!("{:?}", bench.dialog());
    };
    let Control::Value { text, .. } = &sheet.sections[1].rows[0].control else {
        panic!("{sheet:?}");
    };
    let text = text.clone();
    assert!(
        text.starts_with("Viareto ") && text.contains("- rules: 1"),
        "{text}"
    );
    assert!(!text.contains("Private Plans"), "{text}");
    assert_eq!(bench.system.clipboard.borrow().clone(), None);
    bench.set("copy-report", Change::Pressed(Vec::new()));
    assert_eq!(bench.system.clipboard.borrow().clone(), Some(text));
    assert_eq!(bench.dialog(), None);
    assert!(bench.system.opened().is_empty(), "nothing is sent");
}

#[test]
fn a_mistake_of_the_last_time_is_told_once() {
    let store = FakeStore::default();
    let crash = viareto_core::report::Crash::new("crates/core/src/route.rs", 7, "", 1);
    crash.write(&store).unwrap();
    let told = |bench: &Bench| {
        let told = bench.told.iter();
        told.filter(|text| text.contains("made a mistake")).count()
    };
    let bench = Bench::with(store.clone(), Platform::Macos, |_| {});
    assert_eq!(told(&bench), 1);
    let mut bench = Bench::with(store, Platform::Macos, |_| {});
    assert_eq!(told(&bench), 0);
    // The note is still there for the report.
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("show-report", Change::Pressed(Vec::new()));
    let shown = format!("{:?}", bench.dialog());
    assert!(shown.contains("crates/core/src/route.rs:7"), "{shown}");
}
