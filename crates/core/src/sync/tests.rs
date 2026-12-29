use std::path::Path as FilePath;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;

use super::document::Path;
use super::*;
use crate::ports::fake::{FakeFolder, FakeStore};
use crate::rules::{Matcher, MatcherKind, Rule, SourceMatch};
use crate::settings::{SettingsFile, Use};
use crate::target::{AppId, Extra, Launch, Target};

const CHROME: &str = "com.google.Chrome";

/// A computer with its files, and a folder that comes and goes.
struct Computer {
    store: FakeStore,
    /// Its copy of the folder. Two computers that are online have the same.
    folder: FakeFolder,
    system: Platform,
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
}

impl Computer {
    fn new(name: &str, system: Platform) -> Computer {
        let folder = FakeFolder::default();
        name.clone_into(&mut folder.computer.borrow_mut());
        Computer {
            store: FakeStore::default(),
            folder,
            system,
        }
    }

    fn begin(&self, start: Start) -> Option<String> {
        let folder = FilePath::new("/sync");
        begin(&self.store, &self.folder, folder, self.system, start, at(0))
            .expect("the folder is taken")
    }

    fn settings(&self) -> Settings {
        settings::load(&self.store).unwrap().0.settings
    }

    /// Changes the settings, at a time that the test chooses.
    fn change(&self, now: u64, work: impl FnOnce(&mut Settings)) {
        let mut local = local(&self.store).unwrap().expect("it is shared");
        let before = local.settings().settings;
        let mut after = before.clone();
        work(&mut after);
        local.change(&before, &after, at(now));
        self.store.replace(Record::Shared, &local.write()).unwrap();
    }

    fn exchange(&self) -> Exchanged {
        exchange(&self.store, &self.folder, at(1000)).unwrap()
    }

    fn rules(&self) -> Vec<String> {
        let rules = self.settings().rules;
        let line = |rule: &Rule| {
            let off = if rule.enabled { "" } else { " (off)" };
            format!("{}{off}", rule.name)
        };
        rules.iter().map(line).collect()
    }
}

fn rule(name: &str, host: &str, target: Target) -> Rule {
    let mut rule = Rule::new("", name, target);
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
    rule
}

fn add(settings: &mut Settings, rule: Rule) {
    file::add(&mut settings.rules, vec![rule]);
}

/// Two computers with one rule each has.
fn two(one: Platform, two: Platform) -> (Computer, Computer) {
    let (a, b) = (Computer::new("aaaa", one), Computer::new("bbbb", two));
    let mut settings = Settings {
        primary: Some(Target::browser(CHROME)),
        ..Settings::default()
    };
    add(
        &mut settings,
        rule("Work", "work.example", Target::browser(CHROME)),
    );
    let content = settings::write(&settings);
    a.store.replace(Record::Settings, &content).unwrap();
    assert_eq!(a.begin(Start::Create), None);
    b.sync_from(&a);
    b.begin(Start::Take);
    (a, b)
}

impl Computer {
    /// The sync tool brings the file of the other computer.
    fn sync_from(&self, other: &Computer) {
        let content = other.folder.content.borrow().clone();
        *self.folder.content.borrow_mut() = content;
    }
}

/// The sync tool lets one file win, as they do, and both computers look at it
/// until nothing changes any more.
fn meet(winner: &Computer, other: &Computer) -> Vec<Conflict> {
    let mut conflicts = Vec::new();
    other.sync_from(winner);
    for _ in 0..4 {
        conflicts.extend(other.exchange().conflicts);
        winner.sync_from(other);
        conflicts.extend(winner.exchange().conflicts);
        other.sync_from(winner);
    }
    let content = winner.folder.content.borrow().clone();
    assert_eq!(content, other.folder.content.borrow().clone());
    assert_eq!(winner.exchange(), Exchanged::default(), "it is at rest");
    assert_eq!(other.exchange(), Exchanged::default(), "it is at rest");
    conflicts
}

fn file_of(computer: &Computer) -> Value {
    let content = computer.folder.content.borrow().clone().unwrap();
    serde_json::from_slice(&content).unwrap()
}

#[test]
fn the_settings_move_into_the_folder_and_back() {
    let (a, _) = two(Platform::Macos, Platform::Macos);
    assert_eq!(a.store.content(Record::Settings), None);
    assert_eq!(a.rules(), ["Work"]);
    a.change(1, |settings| settings.links.clean = false);
    a.exchange();
    let file = file_of(&a);
    assert_eq!(file["links"]["clean"], false);
    assert_eq!(file["rules"][0]["name"], "Work");
    let own = &file["rules"][0]["systems"]["macos"];
    assert_eq!(own["target"]["browser"], CHROME);

    let before = a.settings();
    let in_folder = a.folder.content.borrow().clone();
    end(&a.store).unwrap();
    assert_eq!(a.store.content(Record::Shared), None);
    assert_eq!(a.settings(), before);
    assert_eq!(a.folder.content.borrow().clone(), in_folder);
    // Now nothing goes there any more.
    assert_eq!(a.exchange(), Exchanged::default());
}

#[test]
fn a_change_arrives_on_the_other_computer() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    assert_eq!(b.settings().rules, a.settings().rules);
    a.change(5, |settings| {
        settings.rules[0].name = "Office".to_owned();
        settings.picker.names = false;
    });
    assert!(!a.exchange().has_news, "it is no news to itself");
    b.sync_from(&a);
    let news = b.exchange();
    assert!(news.has_news && news.conflicts.is_empty());
    assert_eq!(b.rules(), ["Office"]);
    assert!(!b.settings().picker.names);
    // A rule goes away on both.
    b.change(9, |settings| settings.rules.clear());
    b.exchange();
    a.sync_from(&b);
    a.exchange();
    assert!(a.rules().is_empty());
}

#[test]
fn different_changes_of_two_computers_are_both_kept() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    a.change(1, |settings| {
        add(settings, rule("From A", "a.example", Target::Prompt));
        settings.links.https = true;
    });
    // The new rules have the same identity, because each computer counts by
    // itself.
    b.change(2, |settings| {
        add(settings, rule("From B", "b.example", Target::Prompt));
        settings.rules[0].name = "Office".to_owned();
        settings.links.clean = false;
    });
    a.exchange();
    b.exchange();
    assert_eq!(meet(&a, &b), []);
    for computer in [&a, &b] {
        let mut rules = computer.rules();
        assert_eq!(rules.remove(0), "Office");
        rules.sort();
        assert_eq!(rules, ["From A", "From B"]);
        let links = computer.settings().links;
        assert!(links.https && !links.clean);
    }
    assert_eq!(a.settings(), b.settings());
}

#[test]
fn of_two_changes_of_one_rule_the_later_counts_and_the_other_is_kept() {
    // The clock of the first computer decides, whichever file wins.
    for a_wins in [true, false] {
        let (a, b) = two(Platform::Macos, Platform::Macos);
        a.change(10, |settings| {
            settings.rules[0].matchers[0].values = vec!["a.example".to_owned()];
        });
        b.change(20, |settings| {
            settings.rules[0].matchers[0].values = vec!["b.example".to_owned()];
        });
        a.exchange();
        b.exchange();
        let conflicts = if a_wins { meet(&a, &b) } else { meet(&b, &a) };
        let name = "Work".to_owned();
        assert_eq!(
            conflicts,
            [Conflict::Rule { name }],
            "somebody is told once"
        );
        assert_eq!(a.settings(), b.settings());
        assert_eq!(a.rules(), ["Work", "Work (other computer) (off)"]);
        let hosts = a.settings().rules;
        let hosts: Vec<&str> = hosts
            .iter()
            .map(|rule| rule.matchers[0].values[0].as_str())
            .collect();
        assert_eq!(hosts, ["b.example", "a.example"]);
        // The copy is a rule like any other, and can go.
        a.change(30, |settings| settings.rules.truncate(1));
        a.exchange();
        assert_eq!(meet(&a, &b), []);
        assert_eq!(b.rules(), ["Work"]);
    }
}

#[test]
fn a_change_counts_more_than_a_deletion() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    a.change(1, |settings| settings.rules[0].name = "Office".to_owned());
    b.change(2, |settings| settings.rules.clear());
    a.exchange();
    b.exchange();
    meet(&b, &a);
    assert_eq!(a.rules(), ["Office"]);
    assert_eq!(b.rules(), ["Office"]);
}

#[test]
fn two_new_modes_with_one_identity_stay_two() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    let with_mode = |name: &'static str| {
        move |settings: &mut Settings| {
            settings.modes.push(crate::modes::Mode {
                id: "mode-1".to_owned(),
                name: name.to_owned(),
                ..Default::default()
            });
            let mut own = rule(name, "x.example", Target::Prompt);
            own.modes = vec!["mode-1".to_owned()];
            add(settings, own);
        }
    };
    a.change(1, with_mode("Office"));
    b.change(2, with_mode("Home"));
    a.exchange();
    b.exchange();
    meet(&a, &b);
    let settings = a.settings();
    assert_eq!(settings, b.settings());
    assert_eq!(settings.modes.len(), 2);
    for rule in &settings.rules[1..] {
        let mode = settings.modes.iter().find(|mode| rule.modes[0] == mode.id);
        assert_eq!(mode.unwrap().name, rule.name);
    }
}

#[test]
fn a_browser_is_the_same_on_another_system_and_a_profile_is_not() {
    let (mac, windows) = two(Platform::Macos, Platform::Windows);
    mac.change(1, |settings| {
        let profile = Target::profile(CHROME, "Profile 1");
        add(settings, rule("Profile", "p.example", profile));
        let mut from_app = rule("From an app", "s.example", Target::browser(CHROME));
        from_app.sources = vec![SourceMatch {
            app: AppId::new("com.tinyspeck.slackmacgap"),
            label: None,
            extra: Extra::new(),
        }];
        add(settings, from_app);
        add(settings, rule("Ads", "ads.example", Target::Nothing));
        settings.apps.insert("zoom".to_owned(), Use::Off);
    });
    mac.exchange();
    windows.sync_from(&mac);
    windows.exchange();
    let there = windows.settings();
    // The browser is found by its entry when a link comes.
    assert_eq!(there.rules[0].target, Target::browser(CHROME));
    assert_eq!(there.primary, Some(Target::browser(CHROME)));
    for at in [1, 2] {
        assert_eq!(there.rules[at].target, Target::Absent);
        assert!(
            there.rules[at]
                .problems()
                .contains(&crate::rules::RuleProblem::NoTarget)
        );
    }
    assert_eq!(there.rules[3].target, Target::Nothing);
    assert_eq!(there.apps.get("zoom"), Some(&Use::Off));

    // Each system keeps its own answer in one rule.
    let own = Target::profile("Google Chrome", "Profile 4");
    windows.change(5, |settings| settings.rules[1].target = own.clone());
    windows.exchange();
    mac.sync_from(&windows);
    mac.exchange();
    assert_eq!(
        mac.settings().rules[1].target,
        Target::profile(CHROME, "Profile 1")
    );
    let line = file_of(&mac)["rules"][1].clone();
    assert_eq!(line["systems"]["macos"]["target"]["profile"], "Profile 1");
    assert_eq!(line["systems"]["windows"]["target"]["profile"], "Profile 4");
    // A new name on the Mac reaches the other one, with its destination.
    mac.change(6, |settings| settings.rules[1].name = "Clients".to_owned());
    mac.exchange();
    windows.sync_from(&mac);
    assert_eq!(windows.exchange().conflicts, []);
    assert_eq!(windows.settings().rules[1].name, "Clients");
    assert_eq!(windows.settings().rules[1].target, own);
}

#[test]
fn nothing_runs_before_it_was_allowed_on_this_computer() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    let launch = |argument: &str, confirmed| Launch {
        arguments: vec![argument.to_owned()],
        confirmed,
        extra: Extra::new(),
    };
    a.change(1, |settings| {
        settings.rules[0].launch = launch("--mute-audio", true);
    });
    a.exchange();
    let text = String::from_utf8(a.folder.content.borrow().clone().unwrap()).unwrap();
    assert!(!text.contains("confirmed"), "{text}");
    assert!(a.settings().rules[0].launch.confirmed);
    b.sync_from(&a);
    b.exchange();
    let there = b.settings().rules[0].clone();
    assert!(!there.enabled && there.waits_for_consent());

    // Another name says nothing about the switch, which is on in the file.
    b.change(2, |settings| settings.rules[0].name = "Office".to_owned());
    b.exchange();
    a.sync_from(&b);
    a.exchange();
    assert!(a.settings().rules[0].enabled);
    b.change(3, |settings| {
        settings.rules[0].launch.confirmed = true;
        settings.rules[0].enabled = true;
    });
    assert!(b.settings().rules[0].enabled);
    // Other arguments need another yes.
    a.change(4, |settings| {
        settings.rules[0].launch = launch("--kiosk", true);
    });
    a.exchange();
    b.exchange();
    meet(&a, &b);
    assert!(b.settings().rules[0].waits_for_consent());
}

#[test]
fn what_belongs_to_one_computer_stays_there() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    a.change(1, |settings| {
        settings.history.keep = true;
        settings.language = Some("ru".into());
        settings.switched = Some(crate::modes::Switched {
            mode: "default".to_owned(),
            at: 1,
            extra: Extra::new(),
        });
    });
    a.exchange();
    let file = file_of(&a);
    assert!(file.get("history").is_none() && file.get("switched").is_none());
    b.sync_from(&a);
    b.exchange();
    assert!(!b.settings().history.keep && b.settings().switched.is_none());
    assert!(a.settings().history.keep && a.settings().switched.is_some());
    assert!(file.get("language").is_none());
    assert_eq!(b.settings().language, None);
    assert_eq!(a.settings().language.as_deref(), Some("ru"));
}

#[test]
fn half_a_file_is_no_settings() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    let whole = b.folder.content.borrow().clone().unwrap();
    for broken in [&whole[..whole.len() / 2], b"", b"<<<<<<< HEAD\n{}", b"[]"] {
        *b.folder.content.borrow_mut() = Some(broken.to_vec());
        let first = b.exchange();
        assert!(first.trouble.unwrap().contains("cannot be read"));
        assert!(b.exchange().trouble.is_some(), "it is still so");
        assert_eq!(b.rules(), ["Work"]);
        // The file belongs to the others too, so nobody writes over it.
        assert_eq!(b.folder.content.borrow().as_deref(), Some(broken));
        // A change waits until the file is whole again.
        b.change(1, |settings| settings.links.https = !settings.links.https);
        *b.folder.content.borrow_mut() = Some(whole.clone());
        b.exchange();
        assert_eq!(local(&b.store).unwrap().unwrap().folder.trouble, None);
    }
    a.sync_from(&b);
    a.exchange();
    assert_eq!(a.settings().links.https, b.settings().links.https);
}

#[test]
fn a_folder_that_is_away_changes_nothing() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    *a.folder.gone.borrow_mut() = Some("the disk is not there".to_owned());
    a.change(1, |settings| settings.rules[0].name = "Office".to_owned());
    assert_eq!(a.exchange().trouble.unwrap(), "the disk is not there");
    assert_eq!(a.rules(), ["Office"]);
    *a.folder.gone.borrow_mut() = None;
    a.exchange();
    b.sync_from(&a);
    b.exchange();
    assert_eq!(b.rules(), ["Office"]);
    // A tool takes the file away for a moment to replace it.
    *b.folder.content.borrow_mut() = None;
    b.exchange();
    assert_eq!(*b.folder.content.borrow(), None);
    // It does not come back by itself.
    b.exchange();
    assert_eq!(
        b.folder.content.borrow().clone(),
        a.folder.content.borrow().clone()
    );
}

#[test]
fn a_change_by_hand_counts() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    let mut file = file_of(&a);
    file["rules"][0]["name"] = json!("By hand");
    file["links"]["https"] = json!(true);
    let line = json!({ "id": "mine", "name": "New", "position": "before-apps",
        "matchers": [{ "type": "domain", "values": ["new.example"] }],
        "systems": { "macos": { "target": { "type": "prompt" } } } });
    file["rules"].as_array_mut().unwrap().push(line);
    let content = serde_json::to_vec(&file).unwrap();
    *a.folder.content.borrow_mut() = Some(content);
    assert!(a.exchange().has_news);
    assert_eq!(a.rules(), ["By hand", "New"]);
    b.change(3, |settings| settings.links.clean = false);
    b.exchange();
    assert_eq!(meet(&a, &b), []);
    assert_eq!(b.rules(), ["By hand", "New"]);
    assert!(b.settings().links.https && !b.settings().links.clean);
}

#[test]
fn a_newer_version_is_read_by_nobody_and_written_by_nobody() {
    let (_, b) = two(Platform::Macos, Platform::Macos);
    let mut file = file_of(&b);
    file["schema_version"] = json!(SCHEMA_VERSION + 1);
    let content = serde_json::to_vec(&file).unwrap();
    *b.folder.content.borrow_mut() = Some(content.clone());
    assert!(b.exchange().trouble.unwrap().contains("newer Viareto"));
    b.change(1, |settings| settings.links.https = true);
    b.exchange();
    assert_eq!(*b.folder.content.borrow(), Some(content));
    assert_eq!(b.rules(), ["Work"]);
}

#[test]
fn a_part_that_this_version_cannot_read_stays_for_the_others() {
    let (a, _) = two(Platform::Macos, Platform::Macos);
    let mut file = file_of(&a);
    file["rules"][0]["matchers"] = json!("of another version");
    file["links"]["clean"] = json!("sometimes");
    *a.folder.content.borrow_mut() = Some(serde_json::to_vec(&file).unwrap());
    a.exchange();
    let (mut settings, message) = SettingsFile::open(&a.store);
    assert!(message.unwrap().contains("The file stays as it is"));
    assert!(settings.settings().rules.is_empty());
    settings
        .update(|settings| add(settings, rule("New", "n.example", Target::Prompt)))
        .unwrap();
    a.exchange();
    let file = file_of(&a);
    assert_eq!(file["rules"][0]["matchers"], "of another version");
    assert_eq!(file["rules"][1]["name"], "New");
    assert_eq!(file["links"]["clean"], "sometimes");
}

#[test]
fn the_folder_must_still_match_what_the_user_agreed_to() {
    let path = FilePath::new("/sync");
    let (other, _) = two(Platform::Macos, Platform::Macos);
    for start in [Start::Create, Start::Take, Start::TakeAndAdd] {
        let computer = Computer::new("new", Platform::Macos);
        let mine = settings::write(&Settings::default());
        computer.store.replace(Record::Settings, &mine).unwrap();
        if start == Start::Create {
            computer.sync_from(&other);
        }
        let folder = &computer.folder;
        let before = folder.read(path).unwrap();
        let writes = folder.writes.get();
        let error = begin(&computer.store, folder, path, computer.system, start, at(1))
            .expect_err("the choice is out of date");
        assert!(error.to_string().contains("Choose the folder again"));
        assert_eq!(folder.writes.get(), writes);
        assert_eq!(folder.read(path).unwrap(), before);
        assert_eq!(
            computer.store.read(Record::Settings).unwrap().unwrap(),
            mine
        );
        assert_eq!(computer.store.read(Record::Shared).unwrap(), None);
    }
}

#[test]
fn a_folder_with_settings_takes_the_place_of_the_own_ones() {
    let (a, _) = two(Platform::Macos, Platform::Macos);
    for (start, rules) in [
        (Start::Take, vec!["Work"]),
        (Start::TakeAndAdd, vec!["Work", "Mine"]),
    ] {
        let c = Computer::new("cccc", Platform::Macos);
        let mut mine = Settings::default();
        add(&mut mine, rule("Mine", "mine.example", Target::Prompt));
        add(
            &mut mine,
            rule("Work", "work.example", Target::browser(CHROME)),
        );
        mine.links.clean = false;
        mine.history.keep = true;
        c.store
            .replace(Record::Settings, &settings::write(&mine))
            .unwrap();
        c.sync_from(&a);
        let found = look(&c.folder, FilePath::new("/sync")).unwrap();
        assert_eq!(found, Found::Settings { rules: 1 });
        let kept = c.begin(start).expect("the old ones are kept");
        assert!(c.store.files.borrow().contains_key(&kept));
        assert_eq!(c.rules(), rules);
        assert!(c.settings().links.clean && c.settings().history.keep);
    }
}

#[test]
fn two_computers_with_one_number_part_at_the_first_clash() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    // Somebody has moved all data from the first computer to the second one.
    let content = a.store.content(Record::Shared).unwrap();
    b.store.replace(Record::Shared, content.as_bytes()).unwrap();
    let name = |name: &'static str| {
        move |settings: &mut Settings| {
            settings.rules[0].name = name.to_owned();
            add(settings, rule(name, "new.example", Target::Prompt));
        }
    };
    a.change(1, name("One"));
    b.change(2, name("Two"));
    a.exchange();
    let conflicts = meet(&a, &b);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    let mut rules = a.rules();
    rules.sort();
    assert_eq!(rules, ["One", "One (other computer) (off)", "Two", "Two"]);
    assert_eq!(a.settings(), b.settings());
    let number = |computer: &Computer| local(&computer.store).unwrap().unwrap().computer;
    assert_eq!((number(&a), number(&b)), ("aaaa".into(), "bbbb".into()));
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % 1_000_003).unwrap() % sides
    }
}

#[test]
fn whatever_the_sync_tool_does_the_computers_end_up_alike() {
    for seed in 1..12 {
        let mut dice = Dice(seed * 0x9E37_79B9);
        let systems = [Platform::Macos, Platform::Linux, Platform::Macos];
        let names = ["aaaa", "bbbb", "cccc"];
        let all: Vec<Computer> = names
            .into_iter()
            .zip(systems)
            .map(|(name, system)| Computer::new(name, system))
            .collect();
        for (index, computer) in all.iter().enumerate() {
            computer.sync_from(&all[0]);
            computer.begin(if index == 0 {
                Start::Create
            } else {
                Start::Take
            });
        }
        let mut added = Vec::new();
        let mut deleted = Vec::new();
        for step in 0..60 {
            let computer = &all[dice.roll(3)];
            // The clocks of the computers differ by minutes.
            let now = 1000 + step + u64::try_from(dice.roll(200)).unwrap();
            match dice.roll(8) {
                0 | 1 => {
                    let host = format!("h{step}.example");
                    let new = rule(&host, &host, Target::Prompt);
                    computer.change(now, |settings| add(settings, new));
                    added.push(host);
                }
                2 => computer.change(now, |settings| {
                    if !settings.rules.is_empty() {
                        let at = dice.roll(settings.rules.len());
                        settings.rules[at].name = format!("renamed {step}");
                    }
                }),
                3 if dice.roll(3) == 0 => computer.change(now, |settings| {
                    if !settings.rules.is_empty() {
                        let gone = settings.rules.remove(dice.roll(settings.rules.len()));
                        deleted.push(gone.matchers[0].values[0].clone());
                    }
                }),
                4 => computer.change(now, |settings| {
                    if !settings.rules.is_empty() {
                        let one = settings.rules.remove(0);
                        settings.rules.push(one);
                        settings.links.https = !settings.links.https;
                    }
                }),
                5 => computer.sync_from(&all[dice.roll(3)]),
                _ => drop(computer.exchange()),
            }
        }
        // From now on the tool keeps up, and nobody changes anything.
        for _ in 0..4 {
            for (at, computer) in all.iter().enumerate() {
                computer.exchange();
                all[(at + 1) % 3].sync_from(computer);
            }
        }
        let rules = |computer: &Computer| -> Vec<(String, String, bool)> {
            let rules = computer.settings().rules.into_iter();
            rules
                .map(|rule| (rule.id, rule.name, rule.enabled))
                .collect()
        };
        assert_eq!(rules(&all[0]), rules(&all[1]), "seed {seed}");
        assert_eq!(rules(&all[0]), rules(&all[2]), "seed {seed}");
        let content = all[0].folder.content.borrow().clone();
        for computer in &all {
            assert_eq!(computer.exchange(), Exchanged::default(), "seed {seed}");
            assert_eq!(computer.folder.content.borrow().clone(), content);
        }
        let there = all[0].settings().rules;
        for host in added.iter().filter(|host| !deleted.contains(host)) {
            let is_there = |rule: &Rule| rule.matchers[0].values[0] == *host;
            assert!(there.iter().any(is_there), "seed {seed}: {host} is lost");
        }
    }
}

#[test]
fn a_damaged_copy_is_set_aside_and_the_folder_stays() {
    let (a, _) = two(Platform::Macos, Platform::Macos);
    let in_folder = a.folder.content.borrow().clone();
    a.store.replace(Record::Shared, b"{ half").unwrap();
    let (mut settings, message) = SettingsFile::open(&a.store);
    let message = message.unwrap();
    assert!(message.contains("Choose the folder"), "{message}");
    assert!(settings.folder().is_none());
    settings
        .update(|settings| settings.links.https = true)
        .unwrap();
    assert_eq!(a.folder.content.borrow().clone(), in_folder);
    // The user chooses the folder again.
    a.store.remove(Record::Settings).unwrap();
    a.begin(Start::Take);
    assert_eq!(a.rules(), ["Work"]);
}

#[test]
fn the_same_settings_give_the_same_text() {
    let (a, b) = two(Platform::Macos, Platform::Macos);
    b.exchange();
    assert_eq!(
        a.folder.content.borrow().clone(),
        b.folder.content.borrow().clone()
    );
    let content = a.folder.content.borrow().clone().unwrap();
    let document = Document::read(&content).unwrap();
    assert_eq!(document.write(), content);
    // One changed name is one changed line, and the line with its version.
    let before = String::from_utf8(content).unwrap();
    a.change(1, |settings| settings.rules[0].name = "Office".to_owned());
    a.exchange();
    let after = String::from_utf8(a.folder.content.borrow().clone().unwrap()).unwrap();
    let changed = before
        .lines()
        .zip(after.lines())
        .filter(|(old, new)| old != new);
    assert!(changed.count() <= 3);
    assert_eq!(before.lines().count(), after.lines().count());
}

#[test]
fn a_path_is_read_as_it_was_written() {
    let own = |text: &str| text.to_owned();
    for path in [
        Path::Field(own("links"), own("clean")),
        Path::Whole(own("something")),
        Path::ModeOrder,
        Path::RuleOrder,
        Path::Mode(own("a/b%2F")),
        Path::Rule(own("rule-1")),
        Path::Own(own("macos"), own("primary")),
        Path::OwnMode(own("macos"), own("mode-1")),
        Path::OwnRule(own("linux"), own("x/y")),
    ] {
        let mut document = Document::default();
        document.set(path.clone(), None, "aaaa", 1);
        assert!(document.entries.is_empty(), "nothing was deleted");
        document.set(path.clone(), Some(json!({ "name": "x" })), "aaaa", 1);
        document.set(path.clone(), None, "aaaa", 2);
        let read = Document::read(&document.write()).unwrap();
        assert_eq!(read, document, "{path}");
    }
}

/// Another process can stop sharing, then choose a folder at the same path
/// while an earlier read or write is still waiting for the disk.
#[test]
fn an_old_exchange_cannot_change_a_new_choice_of_the_same_path() {
    struct Waiting<'a> {
        owner: &'a Computer,
        read: bool,
    }

    impl Waiting<'_> {
        fn choose_again(&self) {
            end(&self.owner.store).unwrap();
            let next = Computer {
                store: self.owner.store.clone(),
                ..Computer::new("second", self.owner.system)
            };
            next.begin(Start::Create);
        }
    }

    impl Folders for Waiting<'_> {
        fn read(&self, path: &FilePath) -> Result<Option<Vec<u8>>, PortError> {
            if self.read {
                self.choose_again();
                return Err(PortError::new("old read"));
            }
            self.owner.folder.read(path)
        }

        fn create(&self, _: &FilePath, _: &[u8]) -> Result<(), PortError> {
            panic!("an exchange must not start a new folder")
        }

        fn replace(&self, _: &FilePath, _: &[u8]) -> Result<(), PortError> {
            assert!(!self.read);
            self.choose_again();
            Err(PortError::new("old write"))
        }

        fn new_computer(&self) -> Result<String, PortError> {
            Ok("third".into())
        }
    }

    for read in [true, false] {
        let owner = Computer::new("first", Platform::Macos);
        owner.begin(Start::Create);
        owner.change(2, |settings| settings.links.https = true);
        let folder = Waiting {
            owner: &owner,
            read,
        };
        assert_eq!(
            exchange(&owner.store, &folder, at(3)).unwrap(),
            Exchanged::default()
        );
        let current = local(&owner.store).unwrap().unwrap();
        assert_eq!(current.computer, "second");
        assert_eq!(current.folder.trouble, None);
        assert!(current.settings().settings.links.https);
    }
}

mod grants {
    use std::cell::Cell;

    use super::*;
    use crate::ports::{FolderAccess, FolderGrant};

    const FIRST: &[u8] = b"private grant 1";
    const RENEWED: &[u8] = b"private grant 2";

    struct Access<'a> {
        opened: &'a Cell<bool>,
        renewed: Option<FolderGrant>,
    }

    impl FolderAccess for Access<'_> {
        fn renewed(&self) -> Option<&FolderGrant> {
            self.renewed.as_ref()
        }
    }

    impl Drop for Access<'_> {
        fn drop(&mut self) {
            assert!(self.opened.replace(false));
        }
    }

    #[derive(Default)]
    struct Protected {
        files: FakeFolder,
        selected: Cell<bool>,
        opened: Cell<bool>,
        fail_to_remember: Cell<bool>,
        deny_write: Cell<bool>,
        expected: Cell<&'static [u8]>,
    }

    impl Folders for Protected {
        fn remember(&self, _: &FilePath) -> Result<Option<FolderGrant>, PortError> {
            assert!(self.selected.get());
            if self.fail_to_remember.get() {
                return Err(PortError::new("could not save permission"));
            }
            self.expected.set(FIRST);
            Ok(Some(FolderGrant(FIRST.to_vec())))
        }

        fn reopen(
            &self,
            folder: &FilePath,
            grant: Option<&FolderGrant>,
        ) -> Result<Box<dyn FolderAccess + '_>, PortError> {
            assert_eq!(folder, FilePath::new("/sync"));
            if grant.map(|g| g.0.as_slice()) != Some(self.expected.get()) {
                return Err(PortError::new("choose the folder again"));
            }
            assert!(!self.opened.replace(true));
            Ok(Box::new(Access {
                opened: &self.opened,
                renewed: (self.expected.get() == FIRST).then(|| FolderGrant(RENEWED.to_vec())),
            }))
        }

        fn read(&self, folder: &FilePath) -> Result<Option<Vec<u8>>, PortError> {
            assert!(self.selected.get() || self.opened.get(), "no folder access");
            self.files.read(folder)
        }

        fn create(&self, folder: &FilePath, data: &[u8]) -> Result<(), PortError> {
            assert!(self.selected.get());
            assert!(!self.deny_write.get());
            self.files.create(folder, data)
        }

        fn replace(&self, folder: &FilePath, data: &[u8]) -> Result<(), PortError> {
            assert!(
                self.selected.get() || self.opened.get(),
                "access ended too soon"
            );
            if self.deny_write.get() {
                return Err(PortError::new("read only"));
            }
            self.files.replace(folder, data)
        }

        fn new_computer(&self) -> Result<String, PortError> {
            Ok("one".into())
        }
    }

    fn choose(store: &FakeStore, folder: &Protected) -> Result<Option<String>, PortError> {
        folder.selected.set(true);
        let result = begin(
            store,
            folder,
            FilePath::new("/sync"),
            Platform::Macos,
            if folder.files.content.borrow().is_some() {
                Start::Take
            } else {
                Start::Create
            },
            at(1),
        );
        folder.selected.set(false);
        result
    }

    #[test]
    fn only_the_local_copy_keeps_the_grant() {
        let store = FakeStore::default();
        let folder = Protected::default();
        choose(&store, &folder).unwrap();
        let read = || store.read(Record::Shared).unwrap().unwrap();
        let before = read();
        // A read-only look may find a stale grant but cannot save a new one.
        let (_, found) = peek(&store, &folder, at(2)).unwrap().unwrap();
        assert_eq!(found.trouble, None);
        assert!(!folder.opened.get());
        assert_eq!(read(), before);
        assert_eq!(exchange(&store, &folder, at(3)).unwrap().trouble, None);
        assert!(!folder.opened.get());
        assert_ne!(read(), before);

        folder.expected.set(RENEWED);
        let (mut file, _) = SettingsFile::open(store.clone());
        file.update(|settings| settings.links.https = true).unwrap();
        let there = folder.files.content.borrow().clone();
        folder.deny_write.set(true);
        assert_eq!(
            exchange(&store, &folder, at(4)).unwrap().trouble.as_deref(),
            Some("read only")
        );
        assert!(!folder.opened.get());
        assert_eq!(*folder.files.content.borrow(), there);
        folder.deny_write.set(false);
        assert_eq!(exchange(&store, &folder, at(5)).unwrap().trouble, None);
        assert!(!folder.opened.get());
        assert_ne!(*folder.files.content.borrow(), there);

        let local = local(&store).unwrap().unwrap();
        let exported = settings::write(&local.settings().settings);
        let document = folder.files.content.borrow().clone().unwrap();
        let debug = format!("{local:?}");
        for bytes in [&document[..], &exported, debug.as_bytes()] {
            let text = std::str::from_utf8(bytes).unwrap();
            assert!(!text.contains("private grant"));
            assert!(!text.contains("cHJpdmF0ZSBncmFudC"));
            assert!(!text.contains("112, 114, 105, 118"));
        }
        end(&store).unwrap();
        assert!(store.read(Record::Shared).unwrap().is_none());
        assert_eq!(store.read(Record::Settings).unwrap().unwrap(), exported);
    }

    #[test]
    fn a_write_error_still_belongs_to_the_choice_with_a_renewed_grant() {
        let store = FakeStore::default();
        let folder = Protected::default();
        choose(&store, &folder).unwrap();
        let (mut file, _) = SettingsFile::open(store.clone());
        file.update(|settings| settings.links.https = true).unwrap();
        folder.deny_write.set(true);
        let result = exchange(&store, &folder, at(2)).unwrap();
        assert_eq!(result.trouble.as_deref(), Some("read only"));
        let current = local(&store).unwrap().unwrap();
        assert_eq!(current.folder.trouble, result.trouble);
        assert_eq!(current.grant, Some(FolderGrant(RENEWED.to_vec())));
        assert!(!folder.opened.get());
    }

    #[test]
    fn a_failed_grant_changes_neither_the_settings_nor_the_shared_file() {
        let store = FakeStore::default();
        let folder = Protected::default();
        let mine = settings::write(&Settings::default());
        store.replace(Record::Settings, &mine).unwrap();
        folder.fail_to_remember.set(true);
        assert!(choose(&store, &folder).is_err());
        assert_eq!(folder.files.writes.get(), 0);
        assert!(store.read(Record::Shared).unwrap().is_none());
        assert_eq!(store.read(Record::Settings).unwrap().unwrap(), mine);
    }

    #[test]
    fn an_unusable_grant_keeps_routing_local_and_leaves_the_folder_alone() {
        for grant in [
            None,
            Some(json!("invalid!")),
            Some(json!([12])),
            Some(json!("YWJj")),
        ] {
            let store = FakeStore::default();
            let folder = Protected::default();
            choose(&store, &folder).unwrap();
            let (mut file, _) = SettingsFile::open(store.clone());
            file.update(|settings| settings.links.https = true).unwrap();
            let saved = store.read(Record::Shared).unwrap().unwrap();
            let mut value: Value = serde_json::from_slice(&saved).unwrap();
            let record = value.as_object_mut().unwrap();
            if let Some(grant) = grant {
                record.insert("grant".into(), grant);
            } else {
                record.remove("grant");
            }
            store
                .replace(Record::Shared, &serde_json::to_vec(&value).unwrap())
                .unwrap();
            let writes = folder.files.writes.get();
            let result = exchange(&store, &folder, at(6)).unwrap();
            assert_eq!(result.trouble.as_deref(), Some("choose the folder again"));
            assert_eq!(folder.files.writes.get(), writes);
            assert!(settings::load(&store).unwrap().0.settings.links.https);
            end(&store).unwrap();
            choose(&store, &folder).unwrap();
            assert_eq!(exchange(&store, &folder, at(7)).unwrap().trouble, None);
        }
    }
}
