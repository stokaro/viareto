//! The window that writes and tries a script.

use viareto_core::catalog::is_built;
use viareto_core::ports::{ScriptError, ScriptOutput};
use viareto_core::rules::SourceMatch;
use viareto_core::target::Extra;
use viareto_ui_model::Tone;

use super::*;

const WINDOW: Surface = Surface::ScriptEditor;

fn typed(text: &str) -> Change {
    Change::Typed(text.to_owned())
}

impl Bench {
    /// An engine that knows a few words. The script `to X` leaves the link X,
    /// `fail` writes a line and throws, and `app` writes the name of the app.
    fn scripts(change: impl FnOnce(&mut Settings)) -> Bench {
        let mut bench = Bench::new(|settings| {
            settings.primary = Some(Target::browser("safari"));
            change(settings);
        });
        bench.system.script_engine(|input| {
            let (word, rest) = input.script.split_once(' ').unwrap_or((input.script, ""));
            match word {
                "to" => ScriptOutput {
                    link: Ok(rest.to_owned()),
                    console: Vec::new(),
                },
                "fail" => ScriptOutput {
                    link: Err(ScriptError::Threw("Error: no (line 1)".to_owned())),
                    console: vec!["before".to_owned()],
                },
                "app" => ScriptOutput {
                    link: Ok(input.link.to_string()),
                    console: vec![
                        input
                            .source
                            .map_or("nobody".to_owned(), |app| app.name.clone()),
                    ],
                },
                _ => ScriptOutput {
                    link: Ok(input.link.to_string()),
                    console: (0..50).map(|line| line.to_string()).collect(),
                },
            }
        });
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench
    }

    /// Opens the editor for the script of every link.
    fn global(change: impl FnOnce(&mut Settings)) -> Bench {
        let mut bench = Bench::scripts(change);
        bench.set("links", Change::Pressed(Vec::new()));
        bench.set("edit-script", Change::Pressed(Vec::new()));
        bench
    }

    /// Opens the rule editor and the editor for the script of the rule.
    fn of_rule(script: Option<&str>) -> Bench {
        let mut bench = Bench::scripts(|settings| {
            let mut rule = Rule::new("work", "Work", Target::browser("firefox"));
            rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["work.example"])];
            rule.sources = vec![SourceMatch {
                app: "chat".into(),
                label: Some("Chat".to_owned()),
                extra: Extra::new(),
            }];
            rule.script = script.map(str::to_owned);
            settings.rules = vec![rule];
        });
        bench.set("rules", Change::Pressed(Vec::new()));
        bench.set("rule-list", Change::Opened("rule:work".into()));
        bench.press(Surface::RuleEditor, "edit-script", &[]);
        bench
    }

    fn window(&self) -> &Form {
        form(self.script.as_ref().expect("the script is open"))
    }

    fn part(&self, key: &str) -> &Row {
        find_row(self.window(), key).unwrap_or_else(|| panic!("there is no row {key}"))
    }

    fn says(&self, key: &str) -> (&str, &str, Tone) {
        let row = self.part(key);
        match &row.control {
            Control::Value { text, tone, .. } => (&row.label, text, *tone),
            other => panic!("{other:?}"),
        }
    }

    fn write(&mut self, key: &str, text: &str) {
        self.act(WINDOW, Action::Used(key.into(), typed(text)));
    }

    fn push(&mut self, key: &str) {
        self.press(WINDOW, key, &[]);
    }

    fn can(&self, key: &str) -> bool {
        match &self.part("test").control {
            Control::Buttons(buttons) => buttons
                .iter()
                .any(|button| button.key.as_str() == key && button.enabled),
            other => panic!("{other:?}"),
        }
    }

    fn asks(&self) -> Option<&str> {
        match self.script.as_ref()?.dialog.as_ref()? {
            Dialog::Alert(alert) => Some(&alert.title),
            other => panic!("{other:?}"),
        }
    }

    fn links(&self) -> &viareto_core::settings::Links {
        &self.app.settings().links
    }

    fn rule_script(&self) -> Option<&str> {
        self.app.settings().rules[0].script.as_deref()
    }
}

#[test]
fn a_script_is_tried_before_anything_is_saved() {
    let mut bench = Bench::global(|_| {});
    assert!(!bench.can("run") && !bench.can("copy-result"));
    bench.write("code", "to https://b.example/?x=1");
    bench.write("test-link", "a.example");
    assert_eq!(bench.window().reveal, None);
    bench.push("run");
    // The window can be too low for the answer.
    let shown = |bench: &Bench| bench.window().reveal.clone().unwrap();
    let first = shown(&bench);
    assert_eq!(first.rows, ["result", "console"].map(Key::new));
    let expected = ("Result", "https://b.example/?x=1", Tone::Success);
    assert_eq!(bench.says("result"), expected);
    assert_eq!(bench.says("console").1, "No output");
    assert_eq!(bench.opened(), []);
    assert_eq!(bench.links().script, "");

    bench.push("copy-result");
    assert_eq!(
        bench.system.clipboard.borrow().as_deref(),
        Some("https://b.example/?x=1")
    );

    // What stands there is still the result of the script before.
    bench.write("code", "fail");
    assert_eq!(
        bench.says("result"),
        ("Earlier result", "https://b.example/?x=1", Tone::Secondary)
    );
    // The page stays where it is while the user types.
    assert_eq!(shown(&bench), first);
    bench.push("run");
    let second = shown(&bench);
    assert!(second.rows == first.rows && second.turn != first.turn);
    let (label, text, tone) = bench.says("result");
    assert_eq!((label, tone), ("Result", Tone::Error));
    assert!(text.contains("Error: no (line 1)."), "{text}");
    assert!(text.contains("stays as it was"), "{text}");
    assert_eq!(bench.says("console").1, "before");
    assert!(!bench.can("copy-result") && !bench.can("open-result"));
}

#[test]
fn a_test_needs_a_link() {
    let mut bench = Bench::global(|_| {});
    bench.write("code", "app");
    bench.write("test-link", "http://");
    assert_eq!(bench.part("test-link").problem, None);
    bench.push("run");
    assert!(bench.part("test-link").problem.is_some());
    let reveal = bench.window().reveal.as_ref().unwrap();
    assert_eq!(reveal.rows, [Key::new("test-link")]);
    assert_eq!(bench.says("result").2, Tone::Secondary);
    bench.write("test-link", "https://a.example/");
    assert_eq!(bench.part("test-link").problem, None);
    bench.push("run");
    assert_eq!(bench.says("console").1, "nobody");
}

#[test]
fn a_long_output_is_cut() {
    let mut bench = Bench::global(|_| {});
    bench.write("code", "many");
    bench.push("run");
    let text = bench.says("console").1;
    assert_eq!(text.lines().count(), 41);
    assert!(text.ends_with("39\n… and 10 more lines"), "{text}");
}

#[test]
fn only_the_last_run_counts() {
    let mut bench = Bench::global(|_| {});
    bench.hold = true;
    bench.write("code", "to https://first.example/");
    bench.push("run");
    bench.write("code", "to https://second.example/");
    bench.push("run");
    bench.write("code", "to https://third.example/");
    bench.hold = false;
    let jobs = std::mem::take(&mut bench.held);
    assert_eq!(jobs.len(), 2);
    let mut jobs = jobs.into_iter();
    bench.run(jobs.next().unwrap());
    assert_eq!(bench.says("result").2, Tone::Secondary);
    bench.run(jobs.next().unwrap());
    // The user typed on while the script ran.
    assert_eq!(
        bench.says("result"),
        ("Earlier result", "https://second.example/", Tone::Secondary)
    );

    // An answer can come after the window has closed.
    bench.hold = true;
    bench.push("run");
    bench.push("cancel");
    bench.hold = false;
    let job = bench.held.pop().unwrap();
    bench.run(job);
    assert!(bench.script.is_none());
}

#[test]
fn the_first_script_works_at_once_and_the_switch_stays_the_users() {
    let mut bench = Bench::global(|_| {});
    assert!(!bench.row("run-script").enabled);
    bench.write("code", "to https://b.example/");
    bench.push("save");
    assert!(bench.script.is_none());
    assert_eq!(bench.links().script, "to https://b.example/");
    assert!(bench.links().run_script);
    assert!(bench.row("run-script").enabled);
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), [to("Safari", &["https://b.example/"])]);

    bench.set("run-script", Change::Switched(false));
    bench.set("edit-script", Change::Pressed(Vec::new()));
    bench.write("code", "to https://c.example/");
    bench.push("save");
    assert!(!bench.links().run_script);

    bench.set("run-script", Change::Switched(true));
    bench.set("edit-script", Change::Pressed(Vec::new()));
    bench.write("code", " \n");
    bench.push("save");
    assert_eq!(bench.links().script, "");
    assert!(!bench.links().run_script);
}

#[test]
fn changes_are_not_lost_without_a_question() {
    let mut bench = Bench::global(|settings| settings.links.script = "app".to_owned());
    bench.act(WINDOW, Action::Dismissed);
    assert!(bench.script.is_none(), "nothing has changed");

    bench.set("edit-script", Change::Pressed(Vec::new()));
    bench.write("code", "app 2");
    bench.act(WINDOW, Action::Dismissed);
    assert_eq!(bench.asks(), Some("Save the changes to the script?"));
    bench.push("dialog-cancel");
    assert_eq!(bench.asks(), None);
    // The button in the settings brings the window back as it is.
    bench.set("edit-script", Change::Pressed(Vec::new()));
    match &bench.part("code").control {
        Control::Text(field) => assert_eq!(field.text, "app 2"),
        other => panic!("{other:?}"),
    }
    bench.act(WINDOW, Action::Dismissed);
    bench.push("discard");
    assert!(bench.script.is_none());
    assert_eq!(bench.links().script, "app");

    bench.set("edit-script", Change::Pressed(Vec::new()));
    bench.write("code", "app 3");
    bench.act(WINDOW, Action::Dismissed);
    bench.push("save-first");
    assert_eq!(bench.links().script, "app 3");
}

#[test]
fn the_script_of_a_rule_is_saved_with_the_rule() {
    let mut bench = Bench::of_rule(None);
    assert_eq!(bench.window().title, "Script of the Rule");
    bench.write("code", "app");
    bench.push("run");
    assert_eq!(bench.says("console").1, "Chat", "the app of the rule");
    bench.push("save");
    assert!(bench.script.is_none());
    assert_eq!(bench.rule_script(), None, "the rule is not saved yet");
    bench.press(Surface::RuleEditor, "save", &[]);
    assert_eq!(bench.rule_script(), Some("app"));

    bench.set("rule-list", Change::Opened("rule:work".into()));
    bench.press(Surface::RuleEditor, "remove-script", &[]);
    bench.press(Surface::RuleEditor, "save", &[]);
    assert_eq!(bench.rule_script(), None);
}

#[test]
fn a_rule_does_not_close_over_an_open_script() {
    for key in ["save", "cancel"] {
        let mut bench = Bench::of_rule(Some("app"));
        bench.write("code", "app 2");
        bench.press(Surface::RuleEditor, key, &[]);
        assert!(bench.editor.is_some(), "{key}");
        assert_eq!(bench.asks(), Some("Use the changed script?"), "{key}");
        bench.push("save-first");
        assert!(bench.script.is_none() && bench.editor.is_some(), "{key}");
        bench.press(Surface::RuleEditor, "save", &[]);
        assert_eq!(bench.rule_script(), Some("app 2"), "{key}");
    }

    // The same when the window closes, and for another rule.
    let mut bench = Bench::of_rule(Some("app"));
    bench.write("code", "app 2");
    bench.act(Surface::RuleEditor, Action::Dismissed);
    assert!(bench.editor.is_some() && bench.asks().is_some());
    bench.push("dialog-cancel");
    bench.set("rule-add", Change::Pressed(Vec::new()));
    assert!(bench.asks().is_some());
    bench.push("discard");
    assert!(bench.script.is_none());
    assert_eq!(bench.rule_script(), Some("app"));

    // Without changes the window goes with the rule.
    bench.press(Surface::RuleEditor, "edit-script", &[]);
    bench.press(Surface::RuleEditor, "cancel", &[]);
    assert!(bench.editor.is_none() && bench.script.is_none());
}

#[test]
fn a_result_opens_where_it_would_after_the_script() {
    // The rules look at what the script for every link leaves.
    let mut bench = Bench::global(|settings| {
        let mut rule = Rule::new("b", "B", Target::browser("firefox"));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["b.example"])];
        settings.rules = vec![rule];
        settings.links.script = "to https://wrong.example/".to_owned();
        settings.links.run_script = true;
    });
    bench.write("code", "to https://b.example/?utm_source=kept");
    bench.push("run");
    bench.push("open-result");
    assert_eq!(
        bench.opened(),
        [to("Firefox", &["https://b.example/?utm_source=kept"])]
    );
    assert!(bench.script.is_some());

    // The rule in the editor opens it, whatever its conditions say, and its
    // stored script does not run again.
    let mut bench = Bench::of_rule(Some("to https://wrong.example/"));
    bench.write("code", "to https://elsewhere.example/");
    bench.push("run");
    bench.push("open-result");
    assert_eq!(
        bench.opened(),
        [to("Firefox", &["https://elsewhere.example/"])]
    );
    bench.write("code", "to tickets:7");
    bench.push("run");
    bench.push("open-result");
    assert_eq!(*bench.system.handed_over.borrow(), ["tickets:7"]);
}

#[test]
fn the_help_opens_like_a_link() {
    let mut bench = Bench::global(|_| {});
    bench.push("open-help");
    let opened = bench.opened();
    assert!(opened[0].1[0].ends_with("/docs/scripts.md"), "{opened:?}");
}

#[test]
fn a_script_that_cannot_be_saved_stays_in_the_window() {
    let mut bench = Bench::global(|_| {});
    bench.write("code", "app");
    *bench.app.file.store().refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
    bench.push("save");
    assert_eq!(bench.asks(), Some("The script was not saved"));
    *bench.app.file.store().refuse_writes.borrow_mut() = None;
    bench.push("close");
    bench.push("save");
    assert_eq!(bench.links().script, "app");
}

#[test]
fn the_text_says_whether_the_app_of_a_link_is_known() {
    for platform in Platform::ALL {
        let mut bench = Bench::on(platform, |_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("links", Change::Pressed(Vec::new()));
        bench.set("edit-script", Change::Pressed(Vec::new()));
        let text = format!("{:?}", bench.script.as_ref().unwrap().content);
        let is_known = is_built("rules.source-apps", platform);
        assert_eq!(
            text.contains("the name of the app"),
            is_known,
            "{platform:?}"
        );
        assert_eq!(
            text.contains("does not know here"),
            !is_known,
            "{platform:?}"
        );
    }
}
