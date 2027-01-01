use super::*;
use std::time::Duration;
use viareto_core::event::Recorder;
use viareto_core::held;
use viareto_core::ports::fake::{FakeCalendar, FakeFolder, FakeStore, FakeSystem};
use viareto_core::ports::{AtLogin, DataAccess, DefaultBrowser, NextStep, PortError, Utc};
use viareto_core::request::Key as HeldKey;
use viareto_core::rules::{Matcher, MatcherKind, Rule};
use viareto_core::settings::write;
use viareto_ui_model::{
    Arrived, Control, Entry, Form, Item, Picker, Row, Sender, ShellProblem, Table, Taken, Tray,
    audit,
};

use crate::work::{self, Desk};

/// The observer cannot extend a test selection's lifetime.
fn panel_result(path: &str) -> (Change, std::sync::Weak<()>) {
    let permit = std::sync::Arc::new(());
    let observer = std::sync::Arc::downgrade(&permit);
    let path = viareto_ui_model::SelectedPath::holding(path.into(), permit);
    (Change::Files(vec![path]), observer)
}

mod choosing;
mod clipboard;
mod default_browser;
mod diagnostics;
pub(crate) mod edition;
mod folder;
mod history;
pub(crate) mod layout;
pub(crate) mod listing;
mod log;
mod managed;
mod modes;
mod rules;
mod script;
mod services;
mod several;
mod shortcuts;
mod updates;
mod waiting;
mod went;

/// Settings and a rule with two kinds of conditions, with the same data in
/// every language. Only the test that takes pictures gives these to a shell.
pub(crate) fn translated_windows(platform: Platform, tag: &str) -> (Frame, Frame) {
    use viareto_core::text::{best, speaking};

    let language = best([tag]);
    assert_eq!(language.tag, tag);
    speaking(best(["en"]), || {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::browser("chrome"));
            let mut work = Rule::new("work", "Acme", Target::browser("firefox"));
            work.matchers = vec![
                Matcher::new(MatcherKind::Domain, &["docs.example"]),
                Matcher::new(MatcherKind::Parameter, &["account=work"]),
            ];
            settings.rules.push(work);
        });
        bench.press(Surface::TrayMenu, "settings", &[]);
        if tag != "en" {
            bench.set("language", Change::Chosen(tag.into()));
            assert_eq!(bench.app.settings().language.as_deref(), Some(tag));
        }
        let general = bench.options.clone().expect("the settings are open");
        bench.set("rules", Change::Pressed(Vec::new()));
        bench.set("rule-list", Change::Opened("rule:work".into()));
        (general, bench.editor.expect("the rule is open"))
    })
}

/// The same Browsers page as a user with several blocked browsers sees.
/// No real profile names or contents enter the window or the pictures.
pub(crate) fn profile_page(platform: Platform, tag: &str) -> Frame {
    use viareto_core::ports::TitleAccess;
    use viareto_core::ports::fake::browser;
    use viareto_core::target::{Family, ProfilesUnknown};

    let prepare = |system: &FakeSystem| {
        let mut browsers = system.browsers.borrow_mut();
        browsers.clear();
        for (id, name, family) in [
            ("firefox", "Firefox", Family::Firefox),
            ("dev", "Firefox Developer Edition", Family::Firefox),
            ("chrome", "Google Chrome", Family::Chromium),
        ] {
            let mut item = browser(id, name, family);
            if family == Family::Firefox {
                item.data = Some("Browser Data/Firefox".into());
            }
            item.profiles_unknown = Some(ProfilesUnknown::NotPermitted);
            browsers.push(item);
        }
        browsers.push(browser(
            "testing",
            "Google Chrome for Testing",
            Family::Other,
        ));
        browsers.push(browser("nightly", "Nightly", Family::Other));
        let mut opera = browser("opera", "Opera", Family::Chromium);
        opera.capabilities.profiles = false;
        browsers.push(opera);
        if platform == Platform::Macos {
            let mut safari = browser("safari", "Safari", Family::Safari);
            safari.profiles_unknown = Some(ProfilesUnknown::MenuUnused);
            browsers.push(safari);
            let page = viareto_core::text::speaking(viareto_core::text::best([tag]), || {
                viareto_core::word!("mac-protection")
            });
            system.titles.set(TitleAccess::Asks(page));
        }
    };
    viareto_core::text::english(|| {
        let mut bench = Bench::started(platform, true, prepare, |settings| {
            settings.language = Some(tag.to_owned());
        });
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("browsers", Change::Pressed(Vec::new()));
        if platform == Platform::Macos {
            bench.set(
                "shown",
                Change::Selected(vec!["shown/browser:chrome".into()]),
            );
        }
        bench.options.unwrap()
    })
}

#[test]
fn profile_notices_group_browsers_and_name_the_next_step() {
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        for (tag, label) in [("en", "Files & Folders…"), ("ru", "Файлы и папки…")] {
            let page = profile_page(platform, tag);
            let note = |id| {
                let Control::Note { text, buttons, .. } =
                    &find_row(form(&page), id).unwrap().control
                else {
                    panic!("expected a note for {id}");
                };
                (text, buttons)
            };
            let (access, buttons) = note("profiles-refused");
            if platform == Platform::Macos {
                assert_eq!(access.lines().last(), Some("Firefox, Google Chrome"));
                assert_eq!(buttons[0].label, label);
                assert!(
                    access.contains('ⓘ') && access.contains("Viareto"),
                    "{access}"
                );
                assert!(!access.contains("Full Disk") && !access.contains("диску"));
                let (menu, _) = note("menu-profiles");
                assert!(menu.chars().count() < 150, "{menu}");
            } else {
                assert!(buttons.is_empty());
                assert!(
                    access.contains("Firefox, Firefox Developer Edition, Google Chrome"),
                    "{access}"
                );
            }
            let (other, _) = note("no-profiles");
            assert!(
                other.contains("Google Chrome for Testing, Nightly"),
                "{other}"
            );
            assert!(
                other
                    .lines()
                    .any(|line| line.contains("Opera") && !line.contains("Nightly")),
                "{other}"
            );
        }
    }
}

/// Two signed-in workspaces on Apps. For Diagnostics, the file can no
/// longer be read and no workspace details may appear in the report.
pub(crate) fn slack_pages(platform: Platform, tag: &str) -> (Frame, Frame) {
    use viareto_core::ports::fake::slack;
    use viareto_core::target::{ProfilesUnknown, Workspaces};

    viareto_core::text::english(|| {
        let mut bench = Bench::started(
            platform,
            true,
            |system| {
                *system.default_browser.borrow_mut() = stands(true, None);
                *system.at_login.borrow_mut() = Availability::Available(AtLogin::On);
                let app = slack(&[("T123", "acme", "Acme"), ("T456", "other", "Other")]);
                system
                    .schemes
                    .borrow_mut()
                    .push(("slack".into(), app.id.clone()));
                system.apps.borrow_mut().push(app);
            },
            |settings| settings.language = Some(tag.to_owned()),
        );
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("apps", Change::Pressed(Vec::new()));
        let signed_in = bench.options.clone().unwrap();
        let about = bench.row("app/slack").help.as_deref().unwrap();
        assert!(about.contains("Acme") && about.contains("Other"));
        bench
            .system
            .apps
            .borrow_mut()
            .last_mut()
            .unwrap()
            .workspaces = Workspaces::Unknown(ProfilesUnknown::Unreadable);
        bench.set("diagnostics", Change::Pressed(Vec::new()));
        let Control::Note { text, .. } = &bench.row("check/workspaces").control else {
            panic!("a finding about the workspace list");
        };
        let expected = if tag == "ru" {
            "идентификатор"
        } else {
            "workspace ID"
        };
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("Acme") && !text.contains("T123"));
        assert!(bench.opened().is_empty());
        (signed_in, bench.options.unwrap())
    })
}

#[test]
fn slack_diagnostics_explain_which_links_still_work() {
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        for tag in ["en", "ru"] {
            let _ = slack_pages(platform, tag);
        }
    }
}

/// The packaged Windows editor and log, after a single batch of two links.
pub(crate) fn windows_share(tag: &str) -> (Frame, Frame) {
    viareto_core::text::speaking(viareto_core::text::best(["en"]), || {
        let mut bench = shared_batch(tag);
        bench.set("rules", Change::Pressed(Vec::new()));
        bench.set("rule-list", Change::Opened("rule:share".into()));
        let Control::Choice { options, chosen } = &bench.lines("matchers")[0].rows[1].control
        else {
            panic!("a way is chosen");
        };
        assert_eq!(chosen.as_ref().map(Key::as_str), Some("share"));
        assert!(
            options
                .iter()
                .any(|option| option.key.as_str() == "share" && option.enabled)
        );
        (
            bench.editor.expect("the rule is open"),
            bench.log.expect("the log is open"),
        )
    })
}

const SHARED: [&str; 2] = ["https://one.example/", "https://two.example/"];

fn shared_batch(tag: &str) -> Bench {
    let mut bench = Bench::on(Platform::Windows, |settings| {
        settings.primary = Some(Target::browser("firefox"));
        let mut rule = Rule::new("share", "Acme", Target::browser("chrome"));
        rule.matchers = vec![Matcher::new(MatcherKind::Channel, &["share"])];
        settings.rules = vec![rule];
    });
    bench.app.seen.windows_share = true;
    bench.press(Surface::TrayMenu, "settings", &[]);
    if tag != "en" {
        bench.set("language", Change::Chosen(tag.into()));
    }
    bench.press(Surface::TrayMenu, "log", &[]);
    bench.send(Message::Arrived(Arrival {
        texts: SHARED.map(str::to_owned).to_vec(),
        channel: Channel::Share,
        keys: Availability::Available(Keys::NONE),
        source: Source::Unknown(say!("sender-unnamed")),
        force: Force::default(),
        clicked: true,
        held: None,
    }));
    bench
}

#[test]
fn the_packaged_windows_editor_offers_share_in_both_languages() {
    for tag in ["en", "ru"] {
        let _ = windows_share(tag);
    }
}

/// An automation saved by the ordinary Mac application and opened in the sandbox.
#[cfg(target_os = "macos")]
pub(crate) fn sandbox_editor(tag: &str) -> Frame {
    use viareto_core::text::{best, speaking};

    let why = speaking(best([tag]), || viareto_core::word!("mac-no-shortcuts"));
    speaking(best(["en"]), || {
        let mut bench = Bench::started(
            Platform::Macos,
            true,
            |system| system.no_automations.set(Some(why)),
            |settings| {
                settings.primary = Some(Target::browser("chrome"));
                let mut action = automation::new(Platform::Macos);
                action.run = "Archive".into();
                let mut rule = Rule::new("work", "Acme", Target::Automation(action));
                rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["docs.example"])];
                settings.rules.push(rule);
            },
        );
        bench.press(Surface::TrayMenu, "settings", &[]);
        if tag != "en" {
            bench.set("language", Change::Chosen(tag.into()));
        }
        bench.set("rules", Change::Pressed(Vec::new()));
        bench.set("rule-list", Change::Opened("rule:work".into()));
        let frame = bench.editor.expect("the rule is open");
        let target = find_row(form(&frame), "target").expect("the rule has a destination");
        assert_eq!(target.problem, Some(editor::sentence(why)));
        assert!(find_row(form(&frame), "target-automation").is_none());
        frame
    })
}

#[cfg(target_os = "macos")]
#[test]
fn a_saved_shortcut_in_the_sandbox_explains_the_limit_in_both_languages() {
    for tag in ["en", "ru"] {
        let _ = sandbox_editor(tag);
    }
}

#[test]
fn the_translated_windows_pass_the_audit_on_each_system() {
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        let (settings, editor) = translated_windows(platform, "ru");
        assert_eq!(form(&settings).title, "Настройки");
        let warning = find_row(form(&settings), "not-default").unwrap();
        let Control::Note { text, .. } = &warning.control else {
            panic!("a warning");
        };
        assert!(text.starts_with("Ссылки из других приложений"), "{text}");
        assert_eq!(form(&settings).page.as_str(), "general");
        assert_eq!(form(&editor).title, "Изменить правило");
        assert_eq!(form(&settings).find("АВТОЗАПУСК").len(), 1);
        assert!(
            form(&settings)
                .find("Language")
                .iter()
                .any(|found| found.row.key.as_str() == "language")
        );
    }
}

#[test]
fn a_reason_from_the_desktop_follows_the_language() {
    viareto_core::text::english(|| {
        let mut bench = Bench::started(
            Platform::Linux,
            true,
            |system| {
                system.copies_unseen.set(Some("An English explanation"));
            },
            |_| {},
        );
        let before = bench.outcome(Job::Look { apps: Vec::new() });
        bench
            .system
            .copies_unseen
            .set(Some("Объяснение на русском"));
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("language", Change::Chosen("ru".into()));
        // A stale inventory cannot replace a fresh answer even while new
        // jobs are held.
        bench.hold = true;
        bench.send(Message::Done(before));
        assert_eq!(
            bench.app.seen.access.copies_unseen.as_deref(),
            Some("Объяснение на русском")
        );
    });
}

#[test]
fn an_explanation_from_the_shell_keeps_its_meaning_across_languages() {
    viareto_core::text::english(|| {
        let mut bench = Bench::on(Platform::Macos, |_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.signal(Signal::Notices(Err(ShellProblem::MacNoticesOff)));
        let warning = |bench: &Bench| bench.row("warn-default").problem.clone().unwrap();
        assert!(warning(&bench).starts_with("macOS does not show"));
        bench.set("language", Change::Chosen("ru".into()));
        assert!(warning(&bench).starts_with("macOS не показывает"));
        bench.signal(Signal::Notices(Err(ShellProblem::System(
            "Message from macOS".into(),
        ))));
        bench.set("language", Change::Chosen("en".into()));
        assert_eq!(warning(&bench), "Message from macOS");
    });
}

#[test]
fn a_browser_check_can_arrive_in_another_language() {
    viareto_core::text::english(|| {
        let mut bench = Bench::new(|_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.default_browser(false, Some("firefox"));
        let checked = bench.outcome(Job::LookAtDefault);
        bench.set("language", Change::Chosen("ru".into()));
        bench.send(Message::Done(checked));
        let warning = |bench: &Bench| {
            let Control::Note { text, .. } = &bench.row("not-default").control else {
                panic!("a warning");
            };
            text.clone()
        };
        let russian = warning(&bench);
        assert!(
            russian.starts_with("Браузер по умолчанию — Firefox."),
            "{russian}"
        );
        assert!(
            registration::notice(&bench.app.seen.standing)
                .text
                .starts_with("Браузер")
        );
        // Reading the browser again here would give a different answer.
        bench.default_browser(true, None);
        bench.set("language", Change::Chosen("en".into()));
        let english = warning(&bench);
        assert!(
            english.starts_with("Firefox is the default browser"),
            "{english}"
        );
        assert!(
            registration::notice(&bench.app.seen.standing)
                .text
                .starts_with("Firefox")
        );
    });
}

#[test]
fn the_language_changes_in_the_window_and_the_menu_and_the_choice_survives() {
    use viareto_core::text::{best, speaking};

    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        let store = speaking(best(["de", "ru_RU.UTF-8"]), || {
            let mut bench = Bench::on(platform, |_| {});
            bench.press(Surface::TrayMenu, "settings", &[]);
            assert_eq!(bench.form().title, "Настройки");
            bench.set("language", Change::Chosen("en".into()));
            assert_eq!(bench.form().title, "Settings");
            assert!(bench.tray().entries.iter().any(|entry| {
                matches!(entry, Entry::Command(command) if command.label == "Quit Viareto")
            }));
            bench.set("language", Change::Chosen("unknown".into()));
            assert_eq!(bench.form().title, "Settings");
            bench.app.file.store().clone()
        });
        speaking(best(["ru"]), || {
            let mut bench = Bench::with(store, platform, |_| {});
            bench.press(Surface::TrayMenu, "settings", &[]);
            assert_eq!(bench.form().title, "Settings");
            bench.set("language", Change::Chosen("system".into()));
            assert_eq!(bench.form().title, "Настройки");
            assert!(bench.tray().entries.iter().any(|entry| {
                matches!(entry, Entry::Command(command) if command.label == "Завершить Viareto")
            }));
        });
    }
}

#[test]
fn a_menu_change_can_read_the_language_before_the_file_notification() {
    viareto_core::text::english(|| {
        let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("chrome")));
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.edit_file(|settings| settings.language = Some("ru".into()));
        bench.press(Surface::TrayMenu, "primary/browser:safari", &[]);
        assert_eq!(
            bench.app.settings().primary,
            Some(Target::browser("safari"))
        );
        assert_eq!(bench.app.settings().language.as_deref(), Some("ru"));
        assert_eq!(bench.form().title, "Настройки");
        bench.send(Message::SettingsChanged);
        assert_eq!(bench.form().title, "Настройки");
    });
}

#[test]
fn the_language_follows_a_saved_change_and_keeps_an_unknown_tag() {
    viareto_core::text::english(|| {
        let mut bench = Bench::new(|settings| settings.language = Some("future".into()));
        bench.press(Surface::TrayMenu, "settings", &[]);
        assert_eq!(bench.form().title, "Settings");
        assert_eq!(bench.app.settings().language.as_deref(), Some("future"));

        bench.edit_file(|settings| settings.language = Some("ru".into()));
        bench.send(Message::SettingsChanged);
        assert_eq!(bench.form().title, "Настройки");
        *bench.app.file.store().refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
        bench.set("language", Change::Chosen("en".into()));
        assert_eq!(bench.form().title, "Настройки");
        assert_eq!(bench.app.settings().language.as_deref(), Some("ru"));
    });
}

fn form(frame: &Frame) -> &Form {
    match &frame.content {
        Content::Form(form) => form,
        other => panic!("{other:?}"),
    }
}

fn find_row<'a>(form: &'a Form, key: &str) -> Option<&'a Row> {
    form.pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.rows)
        .find(|row| row.key.as_str() == key)
}

fn stands(is_viareto: bool, current: Option<&str>) -> Availability<DefaultBrowser> {
    let app = if is_viareto { Some("viareto") } else { current };
    Availability::Available(DefaultBrowser {
        http: app.map(Into::into),
        https: app.map(Into::into),
    })
}

/// The application with a system in memory. Jobs run one after the other.
struct Bench {
    system: FakeSystem,
    calendar: FakeCalendar,
    app: App<FakeStore>,
    /// The folder for the settings of several computers.
    folder: FakeFolder,
    /// How often the application wants to look there later.
    looks: usize,
    /// What the shell shows now.
    tray: Option<Frame>,
    picker: Option<Frame>,
    /// The window with a destination for each link.
    each: Option<Frame>,
    /// What the shell got ready without showing it.
    prepared: Vec<Picker>,
    /// What a screen reader was asked to say.
    said: Vec<(Surface, String)>,
    options: Option<Frame>,
    welcome: Option<Frame>,
    editor: Option<Frame>,
    script: Option<Frame>,
    history: Option<Frame>,
    log: Option<Frame>,
    /// How often the application asked to be woken.
    wakes: usize,
    /// How often it asked for the end of a moment.
    gathers: usize,
    /// When it wants to look at the mode again.
    ticks: Vec<(usize, Duration)>,
    /// How often the settings window was shown or drawn again.
    drawn: usize,
    told: Vec<String>,
    /// What the application wants done with copied links.
    tidy: settings::Clipboard,
    /// The shortcuts that the system listens for.
    listens: Vec<(Key, Shortcut)>,
    /// Keys that are not free.
    taken: Vec<(Shortcut, Taken)>,
    /// The tokens, with what each was for.
    passed: Vec<(String, &'static str)>,
    menus: usize,
    /// What the application wants of a desktop that assigns the keys.
    wishes: Vec<KeysWish>,
    /// What it wants of the store.
    asked_store: Vec<crate::shop::Wish>,
    asked_updater: Vec<crate::updates::Wish>,
    claims: usize,
    /// The notices that the user can see.
    notices: Vec<Notice>,
    /// How often the user was asked whether Viareto may show notices.
    asked_for_notices: usize,
    /// What the shell was asked to give the links to.
    given: Vec<(Option<PathBuf>, DefaultBrowser)>,
    quits: usize,
    /// Keeps jobs instead of doing them.
    hold: bool,
    held: Vec<Job>,
}

impl Bench {
    fn new(change: impl FnOnce(&mut Settings)) -> Bench {
        Bench::on(Platform::Macos, change)
    }

    fn on(platform: Platform, change: impl FnOnce(&mut Settings)) -> Bench {
        Bench::started(platform, true, |_| {}, change)
    }

    /// The first start on a system that this function prepares.
    fn first(platform: Platform, prepare: impl FnOnce(&FakeSystem)) -> Bench {
        Bench::started(platform, false, prepare, |_| {})
    }

    fn started(
        platform: Platform,
        welcomed: bool,
        prepare: impl FnOnce(&FakeSystem),
        change: impl FnOnce(&mut Settings),
    ) -> Bench {
        let mut settings = Settings::default();
        settings.links.expand = false;
        change(&mut settings);
        let content = String::from_utf8(write(&settings)).unwrap();
        let store = FakeStore::with_settings(&content);
        let memory = Memory {
            welcomed,
            ..Memory::default()
        };
        memory.write(&store).unwrap();
        Bench::with(store, platform, prepare)
    }

    /// Starts Viareto with these files.
    fn with(store: FakeStore, platform: Platform, prepare: impl FnOnce(&FakeSystem)) -> Bench {
        let system = FakeSystem::with_browsers();
        prepare(&system);
        let calendar = FakeCalendar::default();
        calendar.pass(Duration::from_secs(20 * 86_400 + 10 * 3600));
        let mut bench = Bench {
            system,
            app: App::new(store, Box::new(calendar.clone()), Box::new(Utc), platform),
            calendar,
            folder: FakeFolder::default(),
            looks: 0,
            tray: None,
            picker: None,
            each: None,
            prepared: Vec::new(),
            said: Vec::new(),
            options: None,
            welcome: None,
            editor: None,
            script: None,
            history: None,
            log: None,
            wakes: 0,
            gathers: 0,
            ticks: Vec::new(),
            drawn: 0,
            told: Vec::new(),
            tidy: settings::Clipboard::default(),
            listens: Vec::new(),
            taken: Vec::new(),
            passed: Vec::new(),
            menus: 0,
            wishes: Vec::new(),
            asked_store: Vec::new(),
            asked_updater: Vec::new(),
            claims: 0,
            notices: Vec::new(),
            asked_for_notices: 0,
            given: Vec::new(),
            quits: 0,
            hold: false,
            held: Vec::new(),
        };
        bench.signal(Signal::Started);
        bench
    }

    fn asking() -> Bench {
        Bench::new(|settings| settings.primary = Some(Target::Prompt))
    }

    fn signal(&mut self, signal: Signal) {
        self.send(Message::Signal(signal, Availability::Available(Keys::NONE)));
    }

    fn send(&mut self, message: Message) {
        let effects = self.app.handle(message);
        // A job answers after everything else of the message has happened.
        let mut jobs = Vec::new();
        let mut listened = None;
        let mut token = None;
        for effect in effects {
            if let Some(token) = token.take() {
                let what = match &effect {
                    Effect::Show(_) => "a window",
                    Effect::Do(_) => "a job",
                    Effect::OpenMenu => "the menu",
                    Effect::AskDesktop(_) => "a dialog",
                    other => panic!("a token for {other:?}"),
                };
                self.passed.push((token, what));
            }
            match effect {
                Effect::Pass(passed) => token = Some(passed),
                Effect::Show(frame) => {
                    let frame = *frame;
                    assert_eq!(audit(&frame), [], "{frame:?}");
                    match frame.surface {
                        Surface::TrayMenu => self.tray = Some(frame),
                        Surface::Picker => self.picker = Some(frame),
                        Surface::Waiting => self.each = Some(frame),
                        Surface::Settings => {
                            self.drawn += 1;
                            self.options = Some(frame);
                        }
                        Surface::Welcome => self.welcome = Some(frame),
                        Surface::RuleEditor => self.editor = Some(frame),
                        Surface::ScriptEditor => self.script = Some(frame),
                        Surface::History => self.history = Some(frame),
                        Surface::Log => self.log = Some(frame),
                    }
                }
                Effect::Hide(Surface::Picker) => self.picker = None,
                Effect::Hide(Surface::Waiting) => self.each = None,
                Effect::Hide(Surface::Settings) => self.options = None,
                Effect::Hide(Surface::Welcome) => self.welcome = None,
                Effect::Hide(Surface::RuleEditor) => self.editor = None,
                Effect::Hide(Surface::ScriptEditor) => self.script = None,
                Effect::Hide(Surface::History) => self.history = None,
                Effect::Hide(Surface::Log) => self.log = None,
                Effect::Hide(Surface::TrayMenu) => panic!("the menu stays"),
                Effect::Do(job) if self.hold => self.held.push(job),
                Effect::Do(job) => jobs.push(job),
                Effect::Claim => self.claims += 1,
                Effect::AskForNotices => self.asked_for_notices += 1,
                Effect::Notify(notice) => {
                    assert!(notice.buttons.len() <= 2, "{notice:?}");
                    self.notices.retain(|shown| shown.key != notice.key);
                    self.notices.push(notice);
                }
                Effect::Withdraw(key) => self.notices.retain(|shown| shown.key != key),
                Effect::GiveBack { path, successors } => match self.app.platform {
                    Platform::Macos => self.given.push((path, successors)),
                    _ => jobs.push(Job::GiveBack(successors)),
                },
                Effect::Wake => self.wakes += 1,
                Effect::Gather => self.gathers += 1,
                Effect::LookLater => self.looks += 1,
                Effect::Tick(number, wait) => self.ticks.push((number, wait)),
                Effect::Tidy(options) => self.tidy = options,
                Effect::Listen(shortcuts) => listened = Some(shortcuts),
                Effect::OpenMenu => self.menus += 1,
                Effect::AskDesktop(wish) => self.wishes.push(wish),
                Effect::AskStore(wish) => self.asked_store.push(wish),
                Effect::AskUpdater(wish) => self.asked_updater.push(wish),
                Effect::Tell(message) => self.told.push(message),
                Effect::Quit => self.quits += 1,
                Effect::Size(_) => {}
                Effect::Say(surface, words) => self.said.push((surface, words)),
                Effect::Prepare(picker) => self.prepared.push(*picker),
            }
        }
        for job in jobs {
            self.run(job);
        }
        if let Some(shortcuts) = listened {
            self.listen(shortcuts);
        }
    }

    fn run(&mut self, job: Job) {
        let outcome = self.outcome(job);
        self.send(Message::Done(outcome));
    }

    fn outcome(&mut self, job: Job) -> Outcome {
        let events = Recorder::default();
        let desk = Desk {
            ports: self.system.ports(),
            clipboard: &self.system,
            files: &self.system,
            registration: &self.system,
            startup: &self.system,
            keys: &self.system,
            source_apps: &self.system,
            store: self.app.file.store(),
            folders: &self.folder,
            surroundings: &self.system,
            trials: &self.system,
            page_hosts: &self.system,
            windows_share: self.app.seen.windows_share,
            platform: self.app.platform,
            now: self.calendar.now(),
            zone: &Utc,
            listener: &events,
        };
        let outcome = work::run(job, desk);
        let events = events.into_events();
        if !events.is_empty() {
            self.send(Message::Logged(events));
        }
        outcome
    }

    fn click(&mut self, links: &[&str]) {
        self.signal(Signal::Arrived(Arrived {
            links: links.iter().map(|link| (*link).to_owned()).collect(),
            clicked: true,
            ..Arrived::default()
        }));
    }

    fn press(&mut self, surface: Surface, key: &str, held: &[Modifier]) {
        self.act(
            surface,
            Action::Used(key.into(), Change::Pressed(held.to_vec())),
        );
    }

    fn act(&mut self, surface: Surface, action: Action) {
        let frame = match surface {
            Surface::TrayMenu => &self.tray,
            Surface::Settings => &self.options,
            Surface::Welcome => &self.welcome,
            Surface::RuleEditor => &self.editor,
            Surface::ScriptEditor => &self.script,
            Surface::History => &self.history,
            Surface::Log => &self.log,
            Surface::Picker => &self.picker,
            Surface::Waiting => &self.each,
        };
        let serial = frame.as_ref().expect("the surface is open").serial;
        self.signal(Signal::Used(Event {
            surface,
            serial,
            action,
        }));
    }

    /// Changes a control of the settings window.
    fn set(&mut self, key: &str, change: Change) {
        self.act(Surface::Settings, Action::Used(key.into(), change));
    }

    fn form(&self) -> &Form {
        form(self.options.as_ref().expect("the settings are open"))
    }

    /// A row of the welcome window.
    fn greeting(&self, key: &str) -> Option<&Row> {
        find_row(form(self.welcome.as_ref()?), key)
    }

    fn answer(&mut self, key: &str, change: Change) {
        self.act(Surface::Welcome, Action::Used(key.into(), change));
    }

    /// Changes the settings behind Viareto's back.
    fn edit_file(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.app.settings().clone();
        change(&mut settings);
        self.app.file.store().files.borrow_mut().insert(
            viareto_core::ports::Record::Settings.file_name().to_owned(),
            write(&settings),
        );
    }

    /// Changes the default browser behind Viareto's back.
    fn default_browser(&mut self, is_viareto: bool, current: Option<&str>) {
        *self.system.default_browser.borrow_mut() = stands(is_viareto, current);
    }

    fn dialog(&self) -> Option<&Dialog> {
        self.options.as_ref()?.dialog.as_ref()
    }

    fn row(&self, key: &str) -> &Row {
        find_row(self.form(), key).unwrap_or_else(|| panic!("there is no row {key}"))
    }

    fn items(&self, key: &str) -> &[Item] {
        match &self.row(key).control {
            Control::Items(items) => &items.items,
            other => panic!("{other:?}"),
        }
    }

    fn choose(&mut self, key: &str) {
        self.press(Surface::Picker, key, &[]);
    }

    fn picker(&self) -> &Picker {
        match &self.picker.as_ref().expect("the picker is open").content {
            Content::Picker(picker) => picker,
            other => panic!("{other:?}"),
        }
    }

    fn tray(&self) -> &Tray {
        match &self.tray.as_ref().expect("the menu is there").content {
            Content::Tray(tray) => tray,
            other => panic!("{other:?}"),
        }
    }

    /// The keys of the menu's commands, and the checked ones.
    fn commands(&self) -> (Vec<String>, Vec<String>) {
        let commands: Vec<_> = self
            .tray()
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Command(command) => Some(command),
                _ => None,
            })
            .collect();
        let keys = |checked: bool| {
            commands
                .iter()
                .filter(|command| !checked || command.checked == Some(true))
                .map(|command| command.key.to_string())
                .collect()
        };
        (keys(false), keys(true))
    }

    /// The lines of a list, with the cells of each and the name of its group.
    fn cells(&self, surface: Surface) -> Vec<Vec<String>> {
        let groups = self.table(surface).groups.iter();
        groups
            .flat_map(|group| {
                let label = group.label.clone().unwrap_or_default();
                group.records.iter().map(move |record| {
                    let cells = record.cells.iter().map(|cell| cell.text.clone());
                    std::iter::once(label.clone()).chain(cells).collect()
                })
            })
            .collect()
    }

    fn table(&self, surface: Surface) -> &Table {
        let frame = match surface {
            Surface::History => &self.history,
            _ => &self.log,
        };
        match &frame.as_ref().expect("the window is open").content {
            Content::Table(table) => table,
            other => panic!("{other:?}"),
        }
    }

    /// The key of a line, counted from the top.
    fn line(&self, surface: Surface, index: usize) -> Key {
        let mut records = self
            .table(surface)
            .groups
            .iter()
            .flat_map(|group| &group.records);
        records.nth(index).expect("the line is there").key.clone()
    }

    fn opened(&self) -> Vec<(String, Vec<String>)> {
        self.system.opened()
    }
}

fn to(place: &str, links: &[&str]) -> (String, Vec<String>) {
    (
        place.to_owned(),
        links.iter().map(|link| (*link).to_owned()).collect(),
    )
}

#[test]
fn the_menu_marks_the_profiles_unless_the_user_turns_it_off() {
    let mut bench = Bench::asking();
    let badges = |bench: &Bench| -> Vec<_> {
        let entries = bench.tray().entries.iter();
        entries
            .filter_map(|entry| match entry {
                Entry::Command(command) if command.checked.is_some() => {
                    assert!(command.icon.is_some(), "{command:?}");
                    Some((command.key.as_str().to_owned(), command.badge.clone()))
                }
                _ => None,
            })
            .collect()
    };
    let initials = |letters: &str| Some(viareto_ui_model::Badge::Initials(letters.into()));
    let mut expected = [
        ("primary/browser:firefox", None),
        ("primary/browser:chrome", None),
        ("primary/profile:chrome:Default", initials("H")),
        ("primary/profile:chrome:Profile 1", initials("W")),
        ("primary/browser:safari", None),
        ("primary/prompt", None),
    ]
    .map(|(key, badge)| (key.to_owned(), badge));
    assert_eq!(badges(&bench), expected);

    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("badges", Change::Switched(false));
    expected.iter_mut().for_each(|(_, badge)| *badge = None);
    assert_eq!(badges(&bench), expected);
}

#[test]
fn a_container_is_a_place_with_the_color_of_its_tabs() {
    use viareto_core::ports::fake::{container, profile};

    let prepare = |system: &FakeSystem| {
        system.browsers.borrow_mut()[0].profiles = vec![
            profile("Profiles/a", "default"),
            container("Profiles/a", 2, "Work", "orange"),
        ];
    };
    let mut bench = Bench::started(Platform::Macos, true, prepare, |settings| {
        settings.primary = Some(Target::Prompt);
    });
    bench.click(&["https://a.example/"]);
    let key = "profile:firefox:Profiles/a#container=2";
    let entries = &bench.picker().entries;
    let entry = entries.iter().find(|entry| entry.key == key.into());
    let entry = entry.expect("the container is in the picker");
    assert_eq!(
        (entry.name.as_str(), entry.detail.as_deref()),
        ("Work", Some("Firefox"))
    );
    let orange = viareto_ui_model::Badge::Colored("W".into(), [0xff, 0x9f, 0x00]);
    assert_eq!(entry.badge, Some(orange));
    bench.choose(key);
    assert_eq!(
        bench.opened(),
        [to("Firefox (Work)", &["https://a.example/"])]
    );
}

#[test]
fn the_settings_say_how_containers_get_into_the_list() {
    let prepare = |system: &FakeSystem| {
        system.browsers.borrow_mut()[0].closed_containers = true;
    };
    let mut bench = Bench::started(Platform::Macos, true, prepare, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let has_note = |bench: &Bench| find_row(bench.form(), "containers").is_some();
    assert!(!has_note(&bench));
    bench.set("answer-extension", Change::Switched(true));
    assert!(has_note(&bench));
}

#[test]
fn a_browser_without_profiles_in_the_list_has_its_reason_there() {
    use viareto_core::target::ProfilesUnknown;

    for platform in [Platform::Macos, Platform::Linux] {
        let prepare = |system: &FakeSystem| {
            let mut browsers = system.browsers.borrow_mut();
            let firefox = browsers
                .iter_mut()
                .find(|browser| browser.name == "Firefox");
            firefox.unwrap().profiles_unknown = Some(ProfilesUnknown::NotPermitted);
        };
        let mut bench = Bench::started(platform, true, prepare, |_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        let note = |bench: &Bench, key: &str| match &bench.row(key).control {
            Control::Note { text, buttons, .. } => (text.clone(), buttons.len()),
            other => panic!("{other:?}"),
        };
        let safari = "The Safari menu is unavailable.";
        assert_eq!(note(&bench, "no-profiles"), (safari.to_owned(), 0));
        let (text, buttons) = note(&bench, "profiles-refused");
        assert!(text.contains("Firefox"), "{text}");
        // Only macOS has a page for this.
        assert_eq!(buttons, usize::from(platform == Platform::Macos));
        if buttons == 1 {
            bench.press(Surface::Settings, "open-permissions", &[]);
            assert_eq!(
                bench.system.permissions.get(),
                Some(DataAccess::BrowserProfiles)
            );
            // macOS notifies the window when the user returns from Settings.
            bench.system.browsers.borrow_mut()[0].profiles_unknown = None;
            bench.signal(Signal::Opening(Surface::Settings));
            assert!(find_row(bench.form(), "profiles-refused").is_none());
        }
    }
}

#[test]
fn a_sandboxed_edition_asks_for_the_folder_of_each_browser() {
    use viareto_core::ports::fake::{browser, profile};
    use viareto_core::target::{Family, ProfilesUnknown};

    let prepare = |system: &FakeSystem| {
        *system.behind_folder.borrow_mut() =
            vec![profile("Default", "Home"), profile("Profile 1", "Work")];
        let mut browsers = system.browsers.borrow_mut();
        browsers.clear();
        for (id, name, data) in [
            ("chrome", "Google Chrome", "/data/Chrome"),
            ("edge", "Microsoft Edge", "/data/Edge"),
            ("edge-too", "Another Edge", "/data/Edge"),
        ] {
            let mut item = browser(id, name, Family::Chromium);
            item.profiles_unknown = Some(ProfilesUnknown::NotChosen);
            item.data = Some(data.into());
            browsers.push(item);
        }
    };
    let mut bench = Bench::started(Platform::Macos, true, prepare, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let buttons = |bench: &Bench| {
        let row = find_row(bench.form(), "profiles-folders")?;
        let Control::Note { buttons, .. } = &row.control else {
            panic!("{:?}", row.control);
        };
        let labels = buttons.iter().map(|button| button.label.clone());
        Some(labels.collect::<Vec<_>>())
    };
    assert_eq!(
        buttons(&bench).unwrap(),
        [
            "Allow Google Chrome…",
            "Allow Microsoft Edge, Another Edge…"
        ]
    );
    // No page of the system settings helps here, and no other note repeats it.
    assert!(find_row(bench.form(), "profiles-refused").is_none());
    assert!(find_row(bench.form(), "no-profiles").is_none());

    let choose = |bench: &mut Bench, button: &str, folder: &str| {
        bench.press(Surface::Settings, button, &[]);
        let Some(Dialog::File(panel)) = bench.dialog() else {
            panic!("{:?}", bench.dialog());
        };
        let start = match &panel.purpose {
            viareto_ui_model::FileUse::Folder { start } => start.clone(),
            other => panic!("{other:?}"),
        };
        bench.set("profiles-folder", Change::Files(vec![folder.into()]));
        start.unwrap()
    };
    // The panel starts in the folder of the second button.
    let start = choose(&mut bench, "allow-folder/1", "/somewhere");
    assert_eq!(start, std::path::Path::new("/data/Edge"));
    assert!(
        matches!(bench.dialog(), Some(Dialog::Alert(alert)) if alert.text == "another folder"),
        "{:?}",
        bench.dialog()
    );
    bench.press(Surface::Settings, "close", &[]);
    assert_eq!(buttons(&bench).unwrap().len(), 2);

    choose(&mut bench, "allow-folder/0", "/data/Chrome");
    assert_eq!(
        buttons(&bench).unwrap(),
        ["Allow Microsoft Edge, Another Edge…"]
    );
    let list = format!("{:?}", bench.row("shown").control);
    assert!(list.contains("Work"), "{list}");
    choose(&mut bench, "allow-folder/0", "/data/Edge");
    assert_eq!(buttons(&bench), None);
}

#[test]
fn a_sandboxed_edition_offers_a_script_and_says_what_it_gets() {
    use viareto_core::ports::LaunchScript;
    use viareto_core::ports::fake::browser;
    use viareto_core::target::Family;

    const FOLDER: &str = "/scripts/com.stokaro.viareto";
    let prepare = |system: &FakeSystem| {
        *system.launch_script.borrow_mut() = LaunchScript::Missing(FOLDER.into());
        let mut browsers = system.browsers.borrow_mut();
        browsers.clear();
        for (id, name, family) in [
            ("org.mozilla.firefox", "Firefox", Family::Firefox),
            // It has no profiles for anybody, so a script does not help.
            ("com.operasoftware.Opera", "Opera", Family::Chromium),
        ] {
            let mut item = browser(id, name, family);
            item.capabilities.profiles = false;
            item.capabilities.arguments = false;
            browsers.push(item);
        }
    };
    let mut bench = Bench::started(Platform::Macos, true, prepare, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let note = |bench: &Bench, key: &str| match &bench.row(key).control {
        Control::Note { text, buttons, .. } => {
            let labels = buttons.iter().map(|button| button.label.clone());
            (text.clone(), labels.collect::<Vec<_>>())
        }
        other => panic!("{other:?}"),
    };
    let (text, buttons) = note(&bench, "launch-script");
    assert!(
        text.contains("Firefox") && !text.contains("Opera"),
        "{text}"
    );
    assert!(text.contains("gets the address"), "{text}");
    assert_eq!(buttons, ["Add Script…"]);
    // One browser is not in two notes.
    let (others, _) = note(&bench, "no-profiles");
    assert!(
        others.contains("Opera") && !others.contains("Firefox"),
        "{others}"
    );

    let choose = |bench: &mut Bench, folder: &str| {
        bench.press(Surface::Settings, "add-script", &[]);
        assert!(matches!(bench.dialog(), Some(Dialog::File(_))));
        bench.set("script-folder", Change::Files(vec![folder.into()]));
    };
    choose(&mut bench, "/elsewhere");
    assert!(matches!(bench.dialog(), Some(Dialog::Alert(_))));
    bench.press(Surface::Settings, "close", &[]);
    assert_eq!(note(&bench, "launch-script").1, ["Add Script…"]);

    choose(&mut bench, FOLDER);
    assert_eq!(note(&bench, "launch-script").1, ["Show in Finder"]);

    // Viareto notices that somebody has changed it.
    *bench.system.launch_script.borrow_mut() = LaunchScript::Changed(FOLDER.into());
    bench.signal(Signal::Opening(Surface::Settings));
    let (text, buttons) = note(&bench, "launch-script");
    assert!(text.contains("does not use it"), "{text}");
    assert_eq!(buttons, ["Replace Script…", "Show in Finder"]);
}

#[test]
fn the_menu_of_safari_is_used_when_the_user_wants_it() {
    use viareto_core::ports::TitleAccess;
    use viareto_core::ports::fake::profile;
    use viareto_core::target::ProfilesUnknown;

    let prepare = |system: &FakeSystem| {
        system.titles.set(TitleAccess::Asks("Accessibility"));
        *system.menu.borrow_mut() = (Vec::new(), false);
        let mut browsers = system.browsers.borrow_mut();
        let safari = browsers.iter_mut().find(|browser| browser.name == "Safari");
        safari.unwrap().profiles_unknown = Some(ProfilesUnknown::MenuUnused);
    };
    let mut bench = Bench::started(Platform::Macos, true, prepare, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let note = |bench: &Bench| match &bench.row("menu-profiles").control {
        Control::Note { text, buttons, .. } => (text.clone(), buttons[0].label.clone()),
        other => panic!("{other:?}"),
    };
    let (text, button) = note(&bench);
    assert!(text.contains("“Accessibility”"), "{text}");
    assert_eq!(button, "Use Safari Menu…");
    // The system asks, and nobody has said yes so far.
    bench.press(Surface::Settings, "use-menus", &[]);
    let (text, button) = note(&bench);
    assert!(text.contains("“Privacy & Security”"), "{text}");
    assert_eq!(button, "Allow…");
    let names = |bench: &Bench| {
        let settings = bench.app.settings();
        let choices = viareto_core::choice::all(settings, &bench.system.browsers.borrow());
        let names = choices.iter().map(|choice| choice.place.name());
        names
            .filter(|name| name.contains("Safari"))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&bench), ["Safari"]);
    let profiles = vec![
        profile("DefaultProfile", "Personal"),
        profile("Work", "Work"),
    ];
    *bench.system.menu.borrow_mut() = (profiles, true);
    bench.press(Surface::Settings, "use-menus", &[]);
    assert!(find_row(bench.form(), "menu-profiles").is_none());
    assert_eq!(names(&bench).len(), 4, "{:?}", names(&bench));
}

#[test]
fn a_link_with_a_browser_opens_without_a_window() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("safari")));
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), [to("Safari", &["https://a.example/"])]);
    assert!(bench.picker.is_none() && bench.told.is_empty());
}

#[test]
fn the_picker_asks_and_the_choice_opens_the_link_once() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), []);
    let entries: Vec<(&str, Option<char>)> = bench
        .picker()
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.digit))
        .collect();
    assert_eq!(
        entries,
        [
            ("browser:firefox", Some('1')),
            ("browser:chrome", Some('2')),
            ("profile:chrome:Default", Some('3')),
            ("profile:chrome:Profile 1", Some('4')),
            ("browser:safari", Some('5')),
        ]
    );
    assert_eq!(bench.picker().link.as_deref(), Some("https://a.example/"));

    let late = bench.picker.clone().unwrap();
    bench.choose("profile:chrome:Profile 1");
    let expected = [to("Chrome (Work)", &["https://a.example/"])];
    assert_eq!(bench.opened(), expected);
    assert!(bench.picker.is_none());
    // The second press of a double click comes after the picker closed.
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial: late.serial,
        action: Action::Used(
            "profile:chrome:Profile 1".into(),
            Change::Pressed(Vec::new()),
        ),
    }));
    assert_eq!(bench.opened(), expected);
}

#[test]
fn the_shell_gets_a_picker_ready_before_the_first_link() {
    let mut bench = Bench::asking();
    assert!(bench.picker.is_none(), "nobody sees it");
    let [ready] = &bench.prepared[..] else {
        panic!("one picker: {:?}", bench.prepared);
    };
    let ready: Vec<_> = ready
        .entries
        .iter()
        .map(|entry| entry.key.clone())
        .collect();
    bench.click(&["https://example.com/"]);
    let asked: Vec<_> = bench
        .picker()
        .entries
        .iter()
        .map(|entry| entry.key.clone())
        .collect();
    assert_eq!(ready, asked);
    bench.signal(Signal::Opening(Surface::TrayMenu));
    assert_eq!(bench.prepared.len(), 1, "once is enough");
}

#[test]
fn escape_closes_the_picker_and_opens_nothing() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    let serial = bench.picker.as_ref().unwrap().serial;
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial,
        action: Action::Dismissed,
    }));
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened(), []);
}

#[test]
fn links_that_wait_together_are_one_question() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/", "https://b.example/"]);
    let note = |bench: &Bench| bench.picker().note.clone().unwrap().1;
    assert_eq!(note(&bench), "Opens all 2 links");
    bench.click(&["https://c.example/"]);
    assert_eq!(note(&bench), "Opens all 3 links");
    assert_eq!(bench.picker().link, None, "the list has them");

    bench.choose("browser:firefox");
    assert!(bench.picker.is_none());
    let all = [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ];
    assert_eq!(bench.opened(), [to("Firefox", &all)]);
}

#[test]
fn a_held_key_opens_in_the_background() {
    for (platform, modifier) in [
        (Platform::Macos, Modifier::Command),
        (Platform::Linux, Modifier::Control),
        (Platform::Windows, Modifier::Control),
    ] {
        let mut bench = Bench::on(platform, |settings| settings.primary = Some(Target::Prompt));
        bench.click(&["https://a.example/"]);
        bench.press(Surface::Picker, "browser:firefox", &[modifier]);
        let launched = bench.system.launched.borrow();
        assert!(launched[0].options.background, "{platform:?}");
        assert!(!launched[0].options.new_window);
    }
}

#[test]
fn the_context_menu_opens_another_window_or_a_private_one() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    bench.choose("browser:firefox/new-window");
    bench.click(&["https://b.example/"]);
    bench.choose("browser:firefox/private");
    assert!(bench.system.launched.borrow()[0].options.new_window);
    assert_eq!(
        bench.opened()[1],
        to("Firefox (private window)", &["https://b.example/"])
    );
    // Safari has neither, so its menu has only the rule.
    bench.click(&["https://c.example/"]);
    let safari = bench.picker().entries.last().unwrap();
    assert_eq!(safari.menu.len(), 1);
}

#[test]
fn a_choice_with_shift_makes_a_rule_and_says_so() {
    let mut bench = Bench::asking();
    bench.click(&["https://www.docs.example/one"]);
    bench.press(Surface::Picker, "browser:firefox", &[Modifier::Shift]);
    assert_eq!(bench.app.settings().rules.len(), 1);
    assert_eq!(
        bench.told,
        ["A new rule opens links to docs.example in Firefox."]
    );
    // The next link needs no question.
    bench.click(&["https://docs.example/two"]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened().len(), 2);
    assert_eq!(bench.opened()[1].0, "Firefox");
}

#[test]
fn a_rule_that_exists_is_named_instead_of_added() {
    let mut rule = Rule::new("r", "Docs", Target::browser("firefox"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["docs.example"])];
    let mut bench = Bench::new(move |settings| {
        settings.primary = Some(Target::Prompt);
        // A rule of the user that asks comes first.
        let mut ask = Rule::new("ask", "Ask", Target::Prompt);
        ask.matchers = vec![Matcher::new(MatcherKind::Contains, &["docs"])];
        settings.rules = vec![rule, ask];
    });
    // The user wants the picker for one link of the site.
    let ask = "viareto:open?url=https://docs.example/&prompt";
    bench.click(&[ask]);
    let rule_entry = |bench: &Bench, key: &str| {
        let picker = bench.picker();
        let entry = picker
            .entries
            .iter()
            .find(|entry| entry.key.as_str() == key);
        match entry.unwrap().menu.last() {
            Some(Entry::Command(command)) => command.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert!(!rule_entry(&bench, "browser:firefox").enabled);
    assert!(rule_entry(&bench, "browser:safari").enabled);

    bench.press(Surface::Picker, "browser:firefox", &[Modifier::Shift]);
    assert_eq!(bench.app.settings().rules.len(), 2);
    assert!(bench.told[0].contains("already"), "{:?}", bench.told);

    // For another browser there is a new rule, before the one of the user.
    bench.click(&[ask]);
    bench.choose("browser:safari/rule");
    let ids: Vec<&str> = bench
        .app
        .settings()
        .rules
        .iter()
        .map(|rule| rule.id.as_str())
        .collect();
    assert_eq!(ids, ["rule-1", "r", "ask"]);
    bench.click(&["https://docs.example/"]);
    assert_eq!(bench.opened().last().unwrap().0, "Safari");
}

#[test]
fn copying_leaves_one_link_ready_to_join_the_next() {
    let mut bench = Bench::asking();
    let copied = |bench: &Bench| bench.system.clipboard.borrow().clone();
    bench.click(&["https://a.example/"]);
    bench.choose("share");
    assert!(bench.picker.is_some());
    bench.choose("copy");
    assert!(bench.picker.is_some());
    assert_eq!(copied(&bench).as_deref(), Some("https://a.example/"));
    bench.click(&["https://b.example/"]);
    bench.choose("copy");
    let both = "https://a.example/\nhttps://b.example/";
    assert_eq!(copied(&bench).as_deref(), Some(both));
    assert_eq!(bench.picker().waiting.as_ref().unwrap().links.len(), 2);
    assert_eq!(bench.opened(), []);
}

#[test]
fn the_question_names_the_site_for_a_screen_reader() {
    let mut bench = Bench::asking();
    for (links, question) in [
        (&["https://a.example/secret"][..], "a.example"),
        (&["https://a.example/1", "https://a.example/2"], "a.example"),
        (&["https://a.example/", "https://b.example/"], "2 links"),
    ] {
        bench.click(links);
        assert_eq!(
            bench.picker().label,
            format!("Choose a browser for {question}")
        );
        bench.choose("browser:firefox");
    }

    // It is the title of a window as well, which others can see.
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Prompt);
        settings.picker.link = false;
    });
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.picker().label, "Choose a browser for the link");
}

#[test]
fn the_look_of_the_picker_follows_the_settings_at_once() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    let work = |bench: &Bench| bench.picker().entries[3].clone();
    assert_eq!(
        work(&bench).badge,
        Some(viareto_ui_model::Badge::Initials("W".into()))
    );
    assert!(bench.picker().show_names);
    bench.choose("browser:firefox");

    let mut settings = bench.app.settings().clone();
    settings.picker.link = false;
    settings.picker.names = false;
    settings.picker.badges = false;
    settings.picker.icon_size = viareto_core::settings::IconSize::Large;
    settings.browsers = vec![viareto_core::settings::Shown {
        target: Target::browser("safari"),
        shown: true,
        letter: Some('s'),
        launch: Default::default(),
        extra: Default::default(),
    }];
    // The command-line program writes the same file.
    bench.app.file.store().files.borrow_mut().insert(
        viareto_core::ports::Record::Settings.file_name().to_owned(),
        write(&settings),
    );
    bench.click(&["https://a.example/"]);
    let picker = bench.picker();
    assert_eq!(picker.link, None);
    assert!(!picker.show_names);
    assert_eq!(picker.icon_size, viareto_ui_model::Size::Large);
    assert_eq!(picker.entries[0].key.as_str(), "browser:safari");
    assert_eq!(picker.entries[0].letter, Some('s'));
    assert!(picker.entries.iter().all(|entry| entry.badge.is_none()));
}

#[test]
fn a_change_from_the_command_line_shows_at_once() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    bench.press(Surface::TrayMenu, "settings", &[]);
    let checked = |bench: &Bench| bench.commands().1;
    let before = checked(&bench);
    let drawn = bench.drawn;
    bench.edit_file(|settings| settings.primary = Some(Target::browser("safari")));
    assert_eq!(checked(&bench), before);
    bench.send(Message::SettingsChanged);
    assert!(
        checked(&bench).contains(&"primary/browser:safari".to_owned()),
        "{:?}",
        checked(&bench)
    );
    assert!(bench.drawn > drawn);
    // The message says nothing new the second time.
    let drawn = bench.drawn;
    bench.send(Message::SettingsChanged);
    assert_eq!(bench.drawn, drawn);
    assert!(bench.told.is_empty(), "{:?}", bench.told);
}

/// Nobody tells the application that the file was edited, but it reads the
/// file for the next link.
#[test]
fn an_edited_file_shows_with_the_next_link() {
    let mut bench = Bench::new(|settings| settings.tray.hidden = true);
    let visible = |bench: &Bench| {
        let Content::Tray(tray) = &bench.tray.as_ref().unwrap().content else {
            panic!("the menu is a tray menu");
        };
        tray.visible
    };
    assert!(!visible(&bench));
    bench.edit_file(|settings| settings.tray.hidden = false);
    bench.click(&["https://a.example/"]);
    assert!(visible(&bench));
}

/// A click on a page of Firefox.
fn on_page(link: &str) -> (Message, std::sync::mpsc::Receiver<held::Verdict>) {
    let (say, answer) = std::sync::mpsc::channel();
    let arrival = Arrival {
        texts: vec![link.to_owned()],
        channel: Channel::Page,
        keys: Availability::Available(Keys::NONE),
        source: Source::Known(SourceApp {
            id: "firefox".into(),
            name: "Firefox".to_owned(),
            confidence: Confidence::Certain,
        }),
        force: Force::default(),
        clicked: true,
        held: Some(held::Held::new(
            "firefox".into(),
            None,
            None,
            move |verdict| {
                let _ = say.send(verdict);
            },
        )),
    };
    (Message::Arrived(arrival), answer)
}

#[test]
fn a_page_waits_for_the_choice_of_the_user() {
    let mut bench = Bench::asking();
    bench.app.change(|settings| settings.links.extension = true);
    bench.click(&[]);
    assert_eq!(bench.system.page_hosts.borrow().len(), 3);
    let link = "https://a.example/";
    let stay = held::Verdict::Stay(Link::parse(link).unwrap());
    for (choice, expected) in [
        (Some("browser:firefox"), stay.clone()),
        (Some("browser:safari"), held::Verdict::Leave),
        (None, held::Verdict::Leave),
    ] {
        let (message, answer) = on_page(link);
        bench.send(message);
        assert!(answer.try_recv().is_err(), "nobody has chosen yet");
        match choice {
            Some(choice) => bench.choose(choice),
            None => bench.act(Surface::Picker, Action::Dismissed),
        }
        assert_eq!(answer.recv(), Ok(expected), "{choice:?}");
    }
    // The link in its own tab is no new one.
    assert_eq!(bench.opened(), [to("Safari", &[link])]);

    // The extension does not know at once that the option is off.
    bench
        .app
        .change(|settings| settings.links.extension = false);
    let (message, answer) = on_page(link);
    bench.send(message);
    assert_eq!(answer.recv(), Ok(stay));
    assert!(bench.picker.is_none());
    assert_eq!(bench.system.page_hosts.borrow().len(), 0);
}

#[test]
fn the_command_line_can_ask_for_the_picker() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    let link = "https://a.example/";
    bench.send(Message::Arrived(Arrival {
        texts: vec![link.to_owned()],
        channel: Channel::CommandLine,
        keys: Availability::Available(Keys::NONE),
        source: Source::Unknown("a command".to_owned()),
        force: Force {
            prompt: true,
            ..Force::default()
        },
        clicked: true,
        held: None,
    }));
    assert!(!bench.picker().entries.is_empty());
    assert_eq!(bench.system.opened(), []);
}

#[test]
fn a_browser_that_fails_is_replaced_and_the_user_can_read_why() {
    let mut bench = Bench::asking();
    bench.system.broken.borrow_mut().push("safari".into());
    bench.click(&["https://a.example/"]);
    bench.choose("browser:safari");
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);
    assert!(!bench.told.is_empty());

    bench.press(Surface::TrayMenu, "messages", &[]);
    let dialog = bench.tray.as_ref().unwrap().dialog.clone();
    let Some(Dialog::Alert(alert)) = dialog else {
        panic!("{dialog:?}");
    };
    assert!(alert.text.contains("Safari"), "{}", alert.text);
    bench.press(Surface::TrayMenu, "close", &[]);
    assert_eq!(bench.tray.as_ref().unwrap().dialog, None);
    assert!(!bench.commands().0.contains(&"messages".to_owned()));
}

#[test]
fn the_menu_sets_the_primary_browser_and_starts_browsers() {
    let mut bench = Bench::new(|_| {});
    let (keys, checked) = bench.commands();
    assert_eq!(
        keys,
        [
            "become-default",
            "primary/browser:firefox",
            "primary/browser:chrome",
            "primary/profile:chrome:Default",
            "primary/profile:chrome:Profile 1",
            "primary/browser:safari",
            "primary/prompt",
            "open-copied",
            "history",
            "log",
            "settings",
            "feedback",
            "quit",
        ]
    );
    assert_eq!(checked, ["primary/browser:firefox"]);

    bench.press(Surface::TrayMenu, "primary/browser:safari", &[]);
    assert_eq!(bench.commands().1, ["primary/browser:safari"]);
    let stored = bench
        .app
        .file
        .store()
        .content(viareto_core::ports::Record::Settings);
    assert!(stored.unwrap().contains("safari"));

    bench.press(
        Surface::TrayMenu,
        "primary/browser:firefox",
        &[Modifier::Alt],
    );
    assert_eq!(bench.commands().1, ["primary/browser:safari"]);
    assert_eq!(bench.opened(), [to("Firefox", &[])]);

    bench.press(Surface::TrayMenu, "primary/prompt", &[]);
    assert_eq!(bench.app.settings().primary, Some(Target::Prompt));
    assert_eq!(bench.commands().1, ["primary/prompt"]);
}

#[test]
fn a_browser_starts_from_a_menu_of_its_own_where_no_held_key_is_known() {
    for is_known in [true, false] {
        let prepare = |system: &FakeSystem| {
            if !is_known {
                *system.keys.borrow_mut() = Availability::unavailable("Wayland does not tell");
            }
        };
        let firefox = |settings: &mut Settings| settings.primary = Some(Target::browser("firefox"));
        let mut bench = Bench::started(Platform::Linux, true, prepare, firefox);
        let mut starts = Vec::new();
        for entry in &bench.tray().entries {
            match entry {
                Entry::Submenu(submenu) => starts.extend(submenu.entries.clone()),
                Entry::Command(command) => assert!(is_known || command.alternate.is_none()),
                _ => {}
            }
        }
        if is_known {
            assert_eq!(starts, []);
            continue;
        }
        let key = |entry: &Entry| match entry {
            Entry::Command(command) => command.key.clone(),
            other => panic!("{other:?}"),
        };
        let keys: Vec<Key> = starts.iter().map(key).collect();
        assert_eq!(keys[0].as_str(), "start/browser:firefox");
        assert_eq!(keys.len(), 5);
        bench.press(Surface::TrayMenu, "start/browser:safari", &[]);
        assert_eq!(bench.opened(), [to("Safari", &[])]);
        assert_eq!(bench.commands().1, ["primary/browser:firefox"]);
    }
}

#[test]
fn the_menu_shows_what_is_installed_when_it_opens() {
    let mut bench = Bench::new(|_| {});
    bench.system.browsers.borrow_mut().remove(0);
    bench.default_browser(true, None);
    bench.signal(Signal::Opening(Surface::TrayMenu));
    let (keys, checked) = bench.commands();
    assert!(!keys.iter().any(|key| key.contains("firefox")));
    assert!(!keys.contains(&"become-default".to_owned()));
    assert_eq!(checked, ["primary/browser:chrome"]);
}

#[test]
fn the_icon_can_be_the_one_of_the_primary_browser() {
    let mut bench = Bench::new(|settings| {
        settings.tray.icon = viareto_core::settings::TrayIcon::PrimaryBrowser;
        settings.primary = Some(Target::browser("safari"));
    });
    let id = |bench: &Bench| match &bench.tray().icon {
        viareto_ui_model::Icon::App { id, .. } => id.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(id(&bench), "safari");
    bench.press(Surface::TrayMenu, "primary/browser:firefox", &[]);
    assert_eq!(id(&bench), "firefox");
    bench.press(Surface::TrayMenu, "primary/prompt", &[]);
    assert_eq!(id(&bench), "Symbol(Ask)");
}

#[test]
fn the_sender_of_a_link_reaches_the_rules() {
    let mut bench = Bench::new(|settings| {
        let mut rule = Rule::new("r", "Mail", Target::browser("safari"));
        rule.sources = vec![viareto_core::rules::SourceMatch {
            app: "com.example.mail".into(),
            label: None,
            extra: Default::default(),
        }];
        settings.rules = vec![rule];
    });
    let mut arrived = Arrived {
        links: vec!["https://a.example/".to_owned()],
        ..Arrived::default()
    };
    bench.signal(Signal::Arrived(arrived.clone()));
    let mut sent_by = |is_certain| {
        arrived.sender = Sender::App {
            id: "com.example.mail".to_owned(),
            name: "Mail".to_owned(),
            is_certain,
        };
        bench.signal(Signal::Arrived(arrived.clone()));
    };
    // The rule does not say that a guess is enough.
    sent_by(false);
    sent_by(true);
    let places: Vec<String> = bench.opened().into_iter().map(|(place, _)| place).collect();
    assert_eq!(places, ["Firefox", "Firefox", "Safari"]);
}

#[test]
fn a_command_opens_its_links_where_it_says() {
    let mut bench = Bench::new(|settings| {
        let mut rule = Rule::new("r", "Mine", Target::browser("safari"));
        rule.matchers = vec![viareto_core::rules::Matcher::new(
            viareto_core::rules::MatcherKind::Domain,
            &["mine.example"],
        )];
        settings.rules = vec![rule];
    });
    bench.click(&[
        "viareto:open?url=https://mine.example/&url=https://b.example/%3Futm_source%3Dx",
        "viareto:open?url=https://mine.example/&app=Chrome&profile=Work",
        "viareto://start",
    ]);
    let opened = |place: &str, links: &[&str]| {
        let links = links.iter().map(|link| (*link).to_owned()).collect();
        (place.to_owned(), links)
    };
    assert_eq!(
        bench.opened(),
        [
            opened("Safari", &["https://mine.example/"]),
            opened("Firefox", &["https://b.example/"]),
            opened("Chrome (Work)", &["https://mine.example/"]),
            opened("Firefox", &[]),
        ]
    );
    assert!(bench.told.is_empty(), "{:?}", bench.told);
}

#[test]
fn a_command_that_is_refused_opens_nothing_and_says_why() {
    let mut bench = Bench::new(|_| {});
    let page = "viareto:open?url=https://a.example/";
    for (command, why) in [
        (format!("{page}&app=Opera"), "called \"Opera\""),
        (
            format!("{page}&app=chrome&profile=Nobody"),
            "no profile \"Nobody\"",
        ),
        ("viareto:open".to_owned(), "no link"),
        ("viareto:erase".to_owned(), "no command \"erase\""),
    ] {
        bench.click(&[&command, &command]);
        let told = bench.told.pop().expect("a message");
        assert!(told.contains(why), "{command}: {told}");
        assert!(bench.told.is_empty(), "one message: {:?}", bench.told);
    }
    assert!(bench.opened().is_empty());
}

#[test]
fn a_command_can_ask_for_the_picker() {
    let mut bench = Bench::new(|_| {});
    bench.click(&["viareto:open?url=https://a.example/&prompt"]);
    assert!(bench.picker.is_some());
    assert!(bench.opened().is_empty());
}

#[test]
fn the_keys_held_at_the_click_count() {
    let mut bench = Bench::new(|settings| {
        settings.alternative = Target::browser("safari");
        settings.alternative_key = Some(HeldKey::Alt);
    });
    let arrived = Arrived {
        links: vec!["https://a.example/".to_owned()],
        ..Arrived::default()
    };
    bench.send(Message::Signal(
        Signal::Arrived(arrived),
        Availability::Available(Keys::NONE.with(HeldKey::Alt)),
    ));
    assert_eq!(bench.opened()[0].0, "Safari");
}

#[test]
fn quitting_waits_for_links_on_their_way() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    bench.click(&["https://b.example/"]);
    bench.hold = true;
    bench.click(&["https://c.example/"]);
    bench.press(Surface::TrayMenu, "quit", &[]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.quits, 0);
    bench.hold = false;
    while let Some(job) = bench.held.pop() {
        bench.run(job);
    }
    assert_eq!(bench.quits, 1);
    // The next start asks about all three.
    assert_eq!(bench.opened(), []);
    let store = bench.app.file.store();
    assert_eq!(List::read(store).len(), 3);
}

#[test]
fn becoming_the_default_browser_is_up_to_the_shell() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "become-default", &[]);
    assert_eq!(bench.claims, 1);
}

#[test]
fn a_machine_without_a_browser_still_says_what_is_wrong() {
    let mut bench = Bench::asking();
    bench.system.browsers.borrow_mut().clear();
    bench.click(&["https://a.example/"]);
    assert!(bench.picker.is_none());
    assert!(!bench.told.is_empty());
}

#[test]
fn the_menu_opens_the_settings_at_the_page_of_the_last_time() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert_eq!(bench.form().page.as_str(), "general");
    bench.press(Surface::Settings, "links", &[]);
    assert_eq!(bench.form().page.as_str(), "links");

    // The open window comes to the front, and stays as it is.
    let serial = bench.options.as_ref().unwrap().serial;
    let drawn = bench.drawn;
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(bench.drawn > drawn);
    assert_eq!(bench.options.as_ref().unwrap().serial, serial);

    bench.act(Surface::Settings, Action::Dismissed);
    assert!(bench.options.is_none());
    // A program that is started again shows its window as well.
    bench.signal(Signal::Reopened);
    assert_eq!(bench.form().page.as_str(), "links");

    // The page is remembered beside the settings, for the next start.
    let memory = Memory::read(bench.app.file.store());
    assert_eq!(memory.settings_page.as_deref(), Some("links"));
}

#[test]
fn a_change_in_the_settings_takes_effect_at_once_and_is_saved() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("primary", Change::Chosen("browser:safari".into()));
    bench.set("names", Change::Switched(false));
    let stored = |bench: &Bench| {
        let content = viareto_core::ports::Store::read(
            bench.app.file.store(),
            viareto_core::ports::Record::Settings,
        );
        viareto_core::settings::read(&content.unwrap().unwrap()).settings
    };
    assert_eq!(stored(&bench).primary, Some(Target::browser("safari")));
    assert!(!stored(&bench).picker.names);
    // The menu shows the same primary browser.
    assert_eq!(bench.commands().1, ["primary/browser:safari"]);

    // And the other way round.
    bench.press(Surface::TrayMenu, "primary/prompt", &[]);
    let Control::Choice { chosen, .. } = &bench.row("primary").control else {
        panic!("the primary browser is a choice");
    };
    assert_eq!(chosen.as_ref().unwrap().as_str(), "prompt");
}

#[test]
fn the_list_of_browsers_is_ordered_hidden_and_lettered() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let names = |bench: &Bench| -> Vec<String> {
        bench
            .items("shown")
            .iter()
            .map(|item| item.label.clone())
            .collect()
    };
    let before = names(&bench);
    assert_eq!(before[0], "Firefox");
    bench.set(
        "shown",
        Change::Moved {
            item: "shown/browser:safari".into(),
            before: Some("shown/browser:firefox".into()),
        },
    );
    assert_eq!(names(&bench)[..2], ["Safari", "Firefox"]);
    let Control::Items(shown) = &bench.row("shown").control else {
        unreachable!("the browser list");
    };
    assert_eq!(shown.selected, [Key::from("shown/browser:safari")]);
    // The line keeps the keyboard, so a screen reader hears it from here.
    let place = format!("Safari, 1 of {}", before.len());
    assert_eq!(bench.said, [(Surface::Settings, place)]);
    bench.set("shown/browser:chrome/on", Change::Switched(false));
    assert!(
        !bench
            .commands()
            .0
            .contains(&"primary/browser:chrome".to_owned())
    );

    bench.set("shown/browser:firefox/letter", Change::Typed("F".into()));
    bench.set("shown/browser:safari/letter", Change::Typed("f".into()));
    let safari = &bench.items("shown")[0];
    assert_eq!(
        safari.problem.as_deref(),
        Some("The letter F already belongs to Firefox.")
    );
    // What the user typed stays until it is right.
    let Control::Text(field) = &safari.rows[1].control else {
        panic!("the letter is a text field");
    };
    assert_eq!(field.text, "f");
    assert_eq!(bench.app.settings().browsers[0].letter, None);
    bench.set("shown/browser:safari/letter", Change::Typed("s".into()));
    assert_eq!(bench.items("shown")[0].problem, None);
    assert_eq!(bench.app.settings().browsers[0].letter, Some('s'));
}

#[test]
fn a_browser_gets_arguments_with_every_link() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("chrome")));
    bench.press(Surface::TrayMenu, "settings", &[]);
    let is_offered = |bench: &Bench| match &bench.row("shown").control {
        Control::Items(items) => items.buttons[0].enabled,
        other => panic!("{other:?}"),
    };
    assert!(!is_offered(&bench), "no browser is selected");
    for (browser, takes) in [("safari", false), ("chrome", true)] {
        let line = format!("shown/browser:{browser}");
        bench.set("shown", Change::Selected(vec![line.as_str().into()]));
        assert_eq!(is_offered(&bench), takes, "{browser}");
    }
    let detail = |bench: &Bench| {
        let items = bench.items("shown");
        let chrome = items.iter().find(|item| item.label == "Chrome").unwrap();
        chrome.detail.clone()
    };
    assert_eq!(detail(&bench), None);

    bench.set("arguments", Change::Pressed(Vec::new()));
    let Some(Dialog::Sheet(sheet)) = bench.dialog() else {
        panic!("{:?}", bench.dialog());
    };
    assert_eq!(sheet.title, "Launch Arguments for Chrome");
    bench.set("launch-arguments", Change::Typed("--mute-audio\n\n".into()));
    assert_eq!(detail(&bench), None, "nothing is saved yet");
    bench.set("save-arguments", Change::Pressed(Vec::new()));
    assert_eq!(bench.dialog(), None);
    assert_eq!(detail(&bench).as_deref(), Some("--mute-audio"));

    bench.click(&["https://a.example/"]);
    let options = bench.system.launched.borrow()[0].options.clone();
    assert_eq!(options.arguments, ["--mute-audio"]);

    // The menu of the line opens the same dialog. Without a line nothing
    // stays of it.
    bench.set(
        "shown/browser:chrome/arguments",
        Change::Pressed(Vec::new()),
    );
    bench.set("launch-arguments", Change::Typed("\n".into()));
    bench.set("save-arguments", Change::Pressed(Vec::new()));
    let settings = bench.app.settings();
    assert!(
        settings
            .browsers
            .iter()
            .all(|shown| shown.launch.is_empty())
    );
}

#[test]
fn arguments_of_a_browser_from_a_file_wait_for_the_user() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("chrome"));
        settings.browsers = vec![viareto_core::settings::Shown {
            target: Target::browser("chrome"),
            shown: true,
            letter: None,
            launch: viareto_core::target::Launch {
                arguments: vec!["--mute-audio".to_owned()],
                ..Default::default()
            },
            extra: Default::default(),
        }];
    });
    bench.click(&["https://a.example/"]);
    assert!(
        bench.system.launched.borrow()[0]
            .options
            .arguments
            .is_empty()
    );
    bench.press(Surface::TrayMenu, "settings", &[]);
    let detail = bench.items("shown")[0].detail.clone();
    assert_eq!(
        detail.as_deref(),
        Some("Has launch arguments that wait for you")
    );
    bench.set(
        "shown/browser:chrome/arguments",
        Change::Pressed(Vec::new()),
    );
    bench.set("allow-arguments", Change::Switched(true));
    bench.set("save-arguments", Change::Pressed(Vec::new()));
    bench.click(&["https://a.example/"]);
    let options = bench.system.launched.borrow()[1].options.clone();
    assert_eq!(options.arguments, ["--mute-audio"]);
}

#[test]
fn no_key_is_offered_where_nobody_can_tell_which_one_is_held() {
    for is_known in [true, false] {
        let prepare = |system: &FakeSystem| {
            if !is_known {
                *system.keys.borrow_mut() = Availability::unavailable("Wayland does not tell");
            }
        };
        let mut bench = Bench::started(Platform::Linux, true, prepare, |_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        let form = form(bench.options.as_ref().unwrap());
        for key in ["alternative", "alternative-key"] {
            assert_eq!(find_row(form, key).is_some(), is_known, "{key}");
        }
        assert_eq!(
            find_row(form, "for-extension").unwrap().help.is_some(),
            is_known
        );
        let note = find_row(form, "no-keys").map(|row| format!("{:?}", row.control));
        assert_eq!(note.is_some(), !is_known);
        assert!(note.is_none_or(|note| note.contains("because Wayland does not tell.")));
    }
}

#[test]
fn browsers_of_another_computer_are_named_and_can_be_removed() {
    let gone = [
        Target::browser("org.example.gone"),
        Target::profile("chrome", "Profile 9"),
    ];
    let mut bench = Bench::new(|settings| {
        settings.browsers = gone
            .iter()
            .map(|target| viareto_core::settings::Shown {
                target: target.clone(),
                shown: true,
                letter: Some('g'),
                launch: Default::default(),
                extra: viareto_core::target::Extra::new(),
            })
            .collect();
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    let Control::Note { text, .. } = &bench.row("missing").control else {
        panic!("a note has the names");
    };
    println!("{text}");
    assert!(text.starts_with("org.example.gone, "), "{text}");
    assert_eq!(bench.app.settings().browsers.len(), 2);
    bench.press(Surface::Settings, "forget-missing", &[]);
    assert!(bench.app.settings().browsers.is_empty());
    let form = bench.options.as_ref().unwrap();
    assert!(!format!("{form:?}").contains("forget-missing"));
}

#[test]
fn a_shortening_service_is_added_and_removed() {
    let mut bench = Bench::new(|settings| settings.links.expand = true);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.press(Surface::Settings, "add-host", &[]);
    bench.set("host", Change::Typed("not a host".into()));
    bench.press(Surface::Settings, "add", &[]);
    let Some(Dialog::Sheet(sheet)) = bench.dialog() else {
        panic!("the sheet stays open");
    };
    assert!(sheet.sections[0].rows[0].problem.is_some());
    bench.set("host", Change::Typed(" Go.Example.com ".into()));
    bench.press(Surface::Settings, "add", &[]);
    assert_eq!(bench.dialog(), None);
    assert_eq!(bench.app.settings().links.expand_hosts, ["go.example.com"]);
    bench.set(
        "expand-hosts",
        Change::Removed(vec!["expand-hosts/0".into()]),
    );
    assert!(bench.app.settings().links.expand_hosts.is_empty());
}

#[test]
fn everything_is_deleted_after_a_question_only() {
    let mut bench = Bench::new(|settings| settings.links.clean = false);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.press(Surface::Settings, "delete-data", &[]);
    assert!(matches!(bench.dialog(), Some(Dialog::Alert(_))));
    // Escape closes the question and not the window.
    bench.act(Surface::Settings, Action::Dismissed);
    assert_eq!(bench.dialog(), None);
    assert!(!bench.app.settings().links.clean);

    bench.press(Surface::Settings, "delete-data", &[]);
    bench.press(Surface::Settings, "delete", &[]);
    assert_eq!(bench.app.settings(), &Settings::default());
    assert_eq!(bench.dialog(), None);
    assert!(bench.options.is_some());

    // The open window does not bring a file back.
    let extent = Extent {
        width: 900,
        height: 700,
    };
    bench.press(Surface::Settings, "links", &[]);
    bench.signal(Signal::Sized(Surface::Settings, extent));
    let read = |record| Store::read(bench.app.file.store(), record).unwrap();
    assert_eq!(read(viareto_core::ports::Record::Memory), None);
}

#[test]
fn a_window_has_its_size_again_after_a_new_start() {
    let mut bench = Bench::new(|_| {});
    let extent = Extent {
        width: 900,
        height: 700,
    };
    bench.signal(Signal::Sized(Surface::RuleEditor, extent));
    assert_eq!(bench.app.sizes(), [(Surface::RuleEditor, extent)]);
    let memory = Memory::read(bench.app.file.store());
    assert_eq!(memory.windows.get("rule editor"), Some(&(900, 700)));

    let started = bench.app.handle(Message::Signal(
        Signal::Started,
        Availability::Unavailable("nobody asked".into()),
    ));
    let told = started.iter().find_map(|effect| match effect {
        Effect::Size(sizes) => Some(sizes.clone()),
        _ => None,
    });
    assert_eq!(told, Some(vec![(Surface::RuleEditor, extent)]));
}

#[test]
fn a_change_that_cannot_be_saved_goes_back_and_says_why() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    *bench.app.file.store().refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
    bench.set("clean", Change::Switched(false));
    assert!(matches!(bench.row("clean").control, Control::Switch(true)));
    let Some(Dialog::Alert(alert)) = bench.dialog() else {
        panic!("the user has to know");
    };
    assert!(alert.text.contains("the disk is full"), "{}", alert.text);
    bench.press(Surface::Settings, "close", &[]);
    assert_eq!(bench.dialog(), None);
}

#[test]
fn a_control_that_changed_nothing_is_drawn_again() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let (drawn, serial) = (bench.drawn, bench.options.as_ref().unwrap().serial);
    // The switch is on already, so the shell must not be left with another
    // state than the settings have.
    bench.set("clean", Change::Switched(true));
    assert_eq!(bench.drawn, drawn + 1);
    assert_eq!(bench.options.as_ref().unwrap().serial, serial);
}

#[test]
fn starting_at_login_follows_what_the_system_says() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let is_on =
        |bench: &Bench| matches!(bench.row("start-at-login").control, Control::Switch(true));
    assert!(!is_on(&bench));

    // The box is on while the system still thinks.
    bench.hold = true;
    bench.set("start-at-login", Change::Switched(true));
    assert!(is_on(&bench));
    bench.hold = false;
    for job in std::mem::take(&mut bench.held) {
        bench.run(job);
    }
    assert!(is_on(&bench));
    assert_eq!(
        *bench.system.at_login.borrow(),
        Availability::Available(AtLogin::On)
    );

    // Somebody else changed it: the next look shows it.
    *bench.system.at_login.borrow_mut() = Availability::Available(AtLogin::Refused);
    bench.signal(Signal::Reopened);
    assert!(!is_on(&bench));
    let help = bench.row("start-at-login").help.clone().unwrap();
    assert!(help.contains("System Settings"), "{help}");

    // The user's choice in the system counts more than the box.
    *bench.system.refuses_login.borrow_mut() = Some(Ok(AtLogin::Refused));
    bench.set("start-at-login", Change::Switched(true));
    assert!(!is_on(&bench));
    assert!(bench.dialog().is_none());

    *bench.system.refuses_login.borrow_mut() = Some(Err(PortError::new("no permission")));
    bench.set("start-at-login", Change::Switched(true));
    assert!(!is_on(&bench));
    let Some(Dialog::Alert(alert)) = bench.dialog() else {
        panic!("the window says why");
    };
    assert!(alert.text.contains("no permission"), "{}", alert.text);
}

#[test]
fn a_system_without_a_login_item_has_no_row_for_it() {
    let mut bench = Bench::new(|_| {});
    *bench.system.at_login.borrow_mut() = Availability::Unavailable("a sandbox".into());
    bench.press(Surface::TrayMenu, "settings", &[]);
    let has_row = bench
        .form()
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.rows)
        .any(|row| row.key.as_str() == "start-at-login");
    assert!(!has_row);
}

#[test]
fn a_hidden_icon_comes_back_for_a_problem_only() {
    let mut bench = Bench::asking();
    let is_visible = |bench: &Bench| match &bench.tray.as_ref().unwrap().content {
        Content::Tray(tray) => tray.visible,
        other => panic!("{other:?}"),
    };
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("tray-visible", Change::Switched(false));
    assert!(!is_visible(&bench));

    // Starting Viareto again leads back to the settings.
    bench.act(Surface::Settings, Action::Dismissed);
    bench.signal(Signal::Reopened);
    assert!(bench.options.is_some());
    assert!(!is_visible(&bench));

    // News is no reason to show the icon, and a problem is one.
    bench.app.inform("A new rule".to_owned());
    bench.signal(Signal::Reopened);
    assert!(!is_visible(&bench));
    bench.signal(Signal::Failed(ShellProblem::System(
        "Something broke".to_owned(),
    )));
    assert!(is_visible(&bench));
    bench.press(Surface::TrayMenu, "messages", &[]);
    bench.press(Surface::TrayMenu, "close", &[]);
    assert!(!is_visible(&bench));

    bench.set("tray-visible", Change::Switched(true));
    assert!(is_visible(&bench));
}

#[test]
fn the_first_start_explains_viareto_and_no_later_one_does() {
    let mut bench = Bench::first(Platform::Macos, |system| {
        *system.default_browser.borrow_mut() = stands(false, Some("safari"));
    });
    assert!(bench.greeting("about").is_some());
    assert!(bench.greeting("start-at-login").is_some());
    // The browser that had the links goes on with those without a rule.
    assert_eq!(
        bench.app.settings().primary,
        Some(Target::browser("safari"))
    );

    // Another start of the program brings this window and not the settings.
    bench.signal(Signal::Reopened);
    assert!(bench.options.is_none());
    bench.press(Surface::Welcome, "done", &[]);
    assert!(bench.welcome.is_none());
    assert!(Memory::read(bench.app.file.store()).welcomed);

    let mut bench = Bench::new(|_| {});
    assert!(bench.welcome.is_none());
    // The settings have it for later.
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.press(Surface::Settings, "show-welcome", &[]);
    assert!(bench.greeting("about").is_some());
    bench.act(Surface::Welcome, Action::Dismissed);
    assert!(bench.welcome.is_none());
    assert_eq!(bench.app.settings().primary, None);
}

#[test]
fn a_default_browser_that_is_none_does_not_become_the_primary_one() {
    // Another router, or a browser that has gone.
    let bench = Bench::first(Platform::Macos, |system| {
        *system.default_browser.borrow_mut() = stands(false, Some("another-router"));
    });
    assert!(bench.welcome.is_some());
    assert_eq!(bench.app.settings().primary, None);
}

#[test]
fn the_welcome_window_reacts_to_both_answers_of_the_system() {
    let mut bench = Bench::first(Platform::Macos, |system| {
        *system.default_browser.borrow_mut() = stands(false, Some("safari"));
    });
    bench.press(Surface::Welcome, "become-default", &[]);
    assert_eq!(bench.claims, 1);
    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "the user said no".to_owned(),
    ))));
    let row = bench.greeting("not-default").unwrap();
    assert_eq!(row.problem.as_deref(), Some("the user said no"));
    // The window says it, so the menu does not have to.
    assert_eq!(bench.told, [""; 0]);

    bench.press(Surface::Welcome, "become-default", &[]);
    assert_eq!(bench.greeting("not-default").unwrap().problem, None);
    bench.default_browser(true, None);
    bench.signal(Signal::Claimed(Ok(())));
    assert!(bench.greeting("not-default").is_none());
    assert!(bench.greeting("is-default").is_some());
    assert_eq!(
        bench.app.settings().primary,
        Some(Target::browser("safari"))
    );
}

#[test]
fn an_error_about_the_default_browser_is_checked_before_it_is_told() {
    let mut bench = Bench::new(|_| {});
    // macOS has changed it and reports an error all the same.
    bench.default_browser(true, None);
    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "no file".to_owned(),
    ))));
    assert_eq!(bench.told, [""; 0]);

    // The user refused, and knows it.
    bench.default_browser(false, Some("safari"));
    bench.signal(Signal::Claimed(Ok(())));
    assert_eq!(bench.told, [""; 0]);

    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "no file".to_owned(),
    ))));
    assert_eq!(bench.told, ["Viareto is not the default browser: no file"]);
}

#[test]
fn each_system_has_its_own_way_to_the_default_browser() {
    let register = |bench: &mut Bench, step: NextStep| {
        bench.press(Surface::Welcome, "become-default", &[]);
        bench.send(Message::Done(Outcome::Registered(Ok(step))));
    };
    let mut windows = Bench::first(Platform::Windows, |_| {});
    register(&mut windows, NextStep::Settings);
    let Control::Note { text, .. } = &windows.greeting("not-default").unwrap().control else {
        panic!("a note says what to do");
    };
    assert!(text.contains("Windows 10") && text.contains("Windows 11"));

    let mut linux = Bench::first(Platform::Linux, |_| {});
    assert!(linux.greeting("default-command").is_none());
    register(
        &mut linux,
        NextStep::Command("xdg-settings set x".to_owned()),
    );
    let Control::Value { text, code, .. } = &linux.greeting("default-command").unwrap().control
    else {
        panic!("the command can be read");
    };
    assert_eq!((text.as_str(), *code), ("xdg-settings set x", true));
    linux.default_browser(true, None);
    linux.send(Message::Woke);
    assert!(linux.greeting("default-command").is_none());

    // Without a window the menu has the command.
    linux.default_browser(false, None);
    linux.press(Surface::Welcome, "done", &[]);
    linux.send(Message::Done(Outcome::Registered(Ok(NextStep::Command(
        "xdg-settings set x".to_owned(),
    )))));
    assert!(linux.told[0].contains("xdg-settings set x"));
}

#[test]
fn a_change_of_the_default_browser_shows_by_itself() {
    let mut bench = Bench::new(|_| {});
    // Without a window nobody looks.
    assert_eq!(bench.wakes, 0);
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert_eq!(bench.wakes, 1);
    bench.send(Message::Woke);
    assert_eq!(bench.wakes, 2);

    bench.default_browser(true, None);
    bench.send(Message::Woke);
    assert!(find_row(bench.form(), "is-default").is_some());
    assert!(!bench.commands().0.contains(&"become-default".to_owned()));
    assert_eq!(bench.wakes, 2);

    // It is lost again, and the next look at the menu shows it.
    bench.default_browser(false, Some("safari"));
    bench.signal(Signal::Opening(Surface::TrayMenu));
    assert!(bench.commands().0.contains(&"become-default".to_owned()));
    assert_eq!(bench.wakes, 3);
    bench.act(Surface::Settings, Action::Dismissed);
    bench.send(Message::Woke);
    assert_eq!(bench.wakes, 3);
}

#[test]
fn the_default_browser_from_before_stays_known() {
    let mut bench = Bench::new(|_| {});
    // The user chooses another one, and then Viareto.
    bench.default_browser(false, Some("safari"));
    bench.signal(Signal::Opening(Surface::TrayMenu));
    bench.default_browser(true, Some("viareto"));
    bench.signal(Signal::Opening(Surface::TrayMenu));
    let memory = Memory::read(bench.app.file.store());
    assert_eq!(memory.roles.before(), Some(&AppId::new("safari")));
}

#[test]
fn a_problem_in_the_welcome_window_is_told_there() {
    let mut bench = Bench::first(Platform::Macos, |system| {
        *system.refuses_login.borrow_mut() = Some(Err(PortError::new("no permission")));
    });
    bench.answer("start-at-login", Change::Switched(true));
    let dialog = |bench: &Bench| bench.welcome.as_ref().unwrap().dialog.clone();
    let Some(Dialog::Alert(alert)) = dialog(&bench) else {
        panic!("the window says why");
    };
    assert!(alert.text.contains("no permission"));
    bench.press(Surface::Welcome, "close", &[]);
    assert!(bench.welcome.is_some() && dialog(&bench).is_none());

    bench.answer("primary", Change::Chosen("browser:chrome".into()));
    assert_eq!(
        bench.app.settings().primary,
        Some(Target::browser("chrome"))
    );
    bench.signal(Signal::Ending);
    assert!(bench.welcome.is_none());
    assert_eq!(bench.quits, 1);
}

#[test]
fn a_token_goes_to_the_window_that_opens() {
    let taken = |bench: &mut Bench| std::mem::take(&mut bench.passed);
    let with = |signal| Signal::WithToken("t".to_owned(), Box::new(signal));
    let mut bench = Bench::on(Platform::Linux, |_| {});
    bench.signal(with(Signal::Reopened));
    assert_eq!(taken(&mut bench), [("t".to_owned(), "a window")]);
    bench.act(Surface::Settings, Action::Dismissed);

    // A link opens in a browser at once.
    let arrived = Signal::Arrived(Arrived {
        links: vec!["https://a.example/".to_owned()],
        ..Arrived::default()
    });
    bench.signal(with(arrived.clone()));
    assert_eq!(taken(&mut bench), [("t".to_owned(), "a job")]);

    // Or the picker needs the token first, which comes back with the job.
    bench.edit_file(|settings| settings.primary = Some(Target::Prompt));
    bench.hold = true;
    bench.signal(with(arrived));
    assert_eq!(taken(&mut bench), [("t".to_owned(), "a job")]);
    bench.hold = false;
    let job = bench.held.pop().expect("the job of the link");
    let outcome = bench.outcome(job);
    let done = Message::WithToken("t".to_owned(), Box::new(Message::Done(outcome)));
    bench.send(done);
    assert_eq!(taken(&mut bench), [("t".to_owned(), "a window")]);

    // Nothing that draws the menu needs it, except the messages.
    bench.signal(with(Signal::Opening(Surface::TrayMenu)));
    bench.signal(with(Signal::Failed(ShellProblem::System(
        "Something broke".to_owned(),
    ))));
    assert_eq!(taken(&mut bench), []);
    let serial = bench.tray.as_ref().unwrap().serial;
    bench.signal(with(Signal::Used(Event {
        surface: Surface::TrayMenu,
        serial,
        action: Action::Used(menu::MESSAGES.into(), Change::Pressed(Vec::new())),
    })));
    assert_eq!(taken(&mut bench), [("t".to_owned(), "a window")]);
}

#[test]
fn the_first_start_by_the_user_opens_one_window() {
    let mut bench = Bench::first(Platform::Linux, |_| {});
    // The signal comes while the application still looks at the system.
    let effects = {
        let store = FakeStore::default();
        let calendar = Box::new(FakeCalendar::default());
        let mut app = App::new(store, calendar, Box::new(Utc), Platform::Linux);
        let keys = || Availability::Available(Keys::NONE);
        app.handle(Message::Signal(Signal::Started, keys()));
        app.handle(Message::Signal(Signal::Reopened, keys()))
    };
    assert!(effects.is_empty(), "{effects:?}");
    assert!(bench.welcome.is_some());
    bench.act(Surface::Welcome, Action::Dismissed);
    bench.signal(Signal::Reopened);
    assert!(bench.options.is_some());
}

#[test]
fn the_search_words_belong_to_their_own_settings() {
    let mut bench = Bench::on(Platform::Linux, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    let finds = |words, key| {
        bench
            .form()
            .find(words)
            .iter()
            .any(|found| found.row.key.as_str() == key)
    };
    assert!(finds("menu bar", "tray-style"));
    assert!(finds("notification tell", "link-notices"));
    assert!(finds("notification lost", "warn-default"));
    assert!(!finds("notification lost", "link-notices"));
}

#[test]
fn a_desktop_without_a_tray_has_no_settings_for_the_icon() {
    let mut bench = Bench::first(Platform::Linux, |_| {});
    let texts = |frame: &Option<Frame>| format!("{:?}", frame.as_ref().unwrap().content);
    assert!(texts(&bench.welcome).contains("from the icon in the panel"));
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(texts(&bench.options).contains("Show the icon"));

    bench.signal(Signal::HasTray(false));
    assert!(texts(&bench.welcome).contains("from the menu of the settings"));
    let text = texts(&bench.options);
    assert!(text.contains("No place for the icon"));
    assert!(!text.contains("Show the icon") && !text.contains("Icon in the panel"));

    // The user has added a place meanwhile.
    bench.signal(Signal::HasTray(true));
    assert!(texts(&bench.options).contains("Show the icon"));
}

#[test]
fn a_new_link_brings_the_picker_back() {
    let mut bench = Bench::on(Platform::Linux, |settings| {
        settings.primary = Some(Target::Prompt);
    });
    let shown = |bench: &Bench| bench.picker.as_ref().unwrap().serial;
    bench.click(&["https://a.example/"]);
    let before = shown(&bench);
    bench.passed.clear();
    let arrived = Signal::Arrived(Arrived {
        links: vec!["https://b.example/".to_owned()],
        clicked: true,
        ..Arrived::default()
    });
    let done = |bench: &mut Bench, signal| {
        bench.hold = true;
        bench.signal(signal);
        bench.hold = false;
        let job = bench.held.pop().expect("the job of the link");
        let outcome = bench.outcome(job);
        bench.app.handle(Message::Done(outcome))
    };
    let effects = done(&mut bench, arrived);
    let frames: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Show(frame) if frame.surface == Surface::Picker => Some(frame.serial),
            _ => None,
        })
        .collect();
    // The change, and the same frame again, which comes to the front.
    assert_eq!(frames.len(), 2, "{effects:?}");
    assert_eq!(frames[0], frames[1]);
    assert_ne!(frames[0], before);
}

#[test]
fn privacy_button_opens_the_policy_for_this_distribution() {
    let mut bench = Bench::on(Platform::Macos, |settings| {
        settings.primary = Some(Target::browser("chrome"));
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("advanced", Change::Pressed(Vec::new()));
    bench.set("privacy", Change::Pressed(Vec::new()));

    let policy = if cfg!(all(
        target_os = "macos",
        feature = "mac-app-store",
        not(feature = "paddle")
    )) {
        let listing = include_str!("../../../../release/mac-app-store/README.md");
        let page = "https://viareto.com/app-store/privacy";
        assert!(listing.contains(page));
        page
    } else {
        "https://viareto.com/privacy"
    };
    assert_eq!(bench.opened(), [to("Chrome", &[policy])]);
}
