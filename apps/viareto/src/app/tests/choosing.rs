use super::*;
use viareto_core::ports::Record;
use viareto_core::settings::Layout;
use viareto_ui_model::Layout as Shown;

const A: &str = "https://a.example/one";
const B: &str = "https://b.example/";

impl Bench {
    fn find(&mut self, text: &str) {
        let typed = Change::Typed(text.to_owned());
        self.act(Surface::Picker, Action::Used("filter".into(), typed));
    }

    fn always(&mut self, on: bool) {
        let change = Change::Switched(on);
        self.act(Surface::Picker, Action::Used("always".into(), change));
    }

    /// The names of the entries, with their digits.
    fn names(&self) -> Vec<(&str, Option<char>)> {
        let entries = self.picker().entries.iter();
        entries
            .map(|entry| (entry.label.as_str(), entry.digit))
            .collect()
    }

    /// The entry that Return opens.
    fn for_return(&self) -> &str {
        let picker = self.picker();
        picker.entries[picker.start()].label.as_str()
    }

    fn note(&self) -> Option<&str> {
        let note = self.picker().note.as_ref();
        note.map(|(_, note)| note.as_str())
    }

    /// What the line below the entries says about the text.
    fn found(&self) -> Option<&str> {
        self.picker().filter.as_ref()?.found.as_deref()
    }

    fn rule_there(&self) -> Option<&str> {
        self.picker().always.as_ref()?.detail.as_deref()
    }

    fn memory(&self) -> String {
        let memory = Store::read(self.app.file.store(), Record::Memory).unwrap();
        String::from_utf8(memory.unwrap_or_default()).unwrap()
    }
}

#[test]
fn a_language_change_keeps_the_pending_link_and_the_search() {
    viareto_core::text::english(|| {
        let mut bench = Bench::asking();
        bench.click(&[A]);
        bench.find("opera");
        assert_eq!(bench.found(), Some("Nothing found"));
        bench.edit_file(|settings| settings.language = Some("ru".into()));
        bench.send(Message::SettingsChanged);
        assert_eq!(bench.found(), Some("Ничего не найдено"));
        assert!(bench.opened().is_empty());
        bench.find("saf");
        bench.press(Surface::Picker, "browser:safari", &[]);
        assert_eq!(bench.opened(), [to("Safari", &[A])]);
    });
}

#[test]
fn a_part_of_a_name_leaves_the_browsers_with_it() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    let all = bench.picker().entries.len();
    bench.find("saf");
    assert_eq!(bench.names(), [("Safari", Some('1'))]);
    assert_eq!(bench.for_return(), "Safari");
    assert_eq!(bench.found(), Some(&*format!("1 of {all} found")));
    let said = bench.said.last().expect("a screen reader hears it");
    assert_eq!(said.1, format!("1 of {all} found, Return opens Safari"));

    // Without a find nothing opens, and the way back is another text.
    bench.find("opera");
    assert!(bench.names().is_empty());
    assert_eq!(bench.found(), Some("Nothing found"));
    assert_eq!(bench.said.last().unwrap().1, "Nothing found");
    bench.find("");
    assert_eq!(bench.names().len(), all);
    assert!(bench.opened().is_empty());

    bench.find("saf");
    bench.press(Surface::Picker, "browser:safari", &[]);
    assert_eq!(bench.opened(), [to("Safari", &[A])]);
    // The next question starts from the beginning.
    bench.click(&[B]);
    assert_eq!(bench.names().len(), all);
}

#[test]
fn a_further_link_leaves_the_text_and_the_check_box_alone() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.find("saf");
    bench.always(true);
    bench.click(&["https://a.example/two"]);
    assert_eq!(bench.names().len(), 1);
    let on = |bench: &Bench| bench.picker().always.as_ref().map(|it| it.check.on);
    assert_eq!(on(&bench), Some(Some(true)));
    // The links have no site in common any more, so there is no rule to make.
    bench.click(&[B]);
    assert_eq!(on(&bench), None);
    bench.press(Surface::Picker, "browser:safari", &[]);
    assert_eq!(bench.opened().len(), 1);
    assert!(bench.app.settings().rules.is_empty());
}

#[test]
fn the_check_box_makes_a_rule_of_any_choice() {
    let mut bench = Bench::asking();
    for (key, expected) in [
        ("browser:safari", ("Safari", false)),
        ("browser:firefox/new-window", ("Firefox", true)),
        (
            "browser:firefox/private",
            ("Firefox (private window)", false),
        ),
    ] {
        bench.edit_file(|settings| settings.rules.clear());
        bench.told.clear();
        bench.click(&[A]);
        assert_eq!(bench.rule_there(), None);
        bench.always(true);
        assert!(bench.opened().len() < 6);
        bench.press(Surface::Picker, key, &[]);
        let place = expected.0;
        let told = format!("A new rule opens links to a.example in {place}.");
        assert_eq!(bench.told, [told], "{key}");
        let [rule] = &bench.app.settings().rules[..] else {
            panic!("one rule for {key}");
        };
        assert_eq!(rule.new_window, expected.1, "{key}");
        // The next link needs no question.
        bench.click(&["https://a.example/two"]);
        assert!(bench.picker.is_none(), "{key}");
        assert_eq!(bench.opened().last().unwrap().0, place);
    }
}

#[test]
fn another_choice_changes_the_rule_that_the_picker_made() {
    let mut bench = Bench::asking();
    let ask = format!("viareto:open?url={A}&prompt");
    bench.click(&[A]);
    bench.press(Surface::Picker, "browser:firefox", &[Modifier::Shift]);
    bench.told.clear();
    bench.click(&[&ask]);
    assert_eq!(bench.rule_there(), Some("A rule opens it in Firefox"));
    bench.always(true);
    bench.press(Surface::Picker, "browser:safari", &[]);
    assert_eq!(
        bench.told,
        ["The rule for a.example opens its links in Safari now."]
    );
    assert_eq!(bench.app.settings().rules.len(), 1);
    bench.click(&[A]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened().last().unwrap().0, "Safari");
}

#[test]
fn a_rule_from_a_choice_opens_the_next_link() {
    // A rule that asks comes before the one for the site, which gets no link.
    let mut bench = Bench::new(|settings| {
        let mut ask = Rule::new("ask", "Ask", Target::Prompt);
        ask.matchers = vec![Matcher::new(MatcherKind::Contains, &["a.example"])];
        let mut late = Rule::new("late", "a.example", Target::browser("firefox"));
        late.matchers = vec![Matcher::new(MatcherKind::Domain, &["a.example"])];
        settings.rules = vec![ask, late];
    });
    bench.click(&[A]);
    assert_eq!(bench.rule_there(), None);
    bench.always(true);
    bench.press(Surface::Picker, "browser:firefox", &[]);
    bench.click(&[A]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened().len(), 2);
}

#[test]
fn the_last_choice_for_a_site_is_marked_and_never_opens_by_itself() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    let usual = bench.for_return().to_owned();
    assert_ne!(usual, "Safari");
    bench.press(Surface::Picker, "browser:safari", &[]);
    // Nothing is stored until the user wants it.
    assert!(!bench.memory().contains("a.example"));
    bench.click(&[A]);
    assert_eq!((bench.for_return(), bench.note()), (&*usual, None));

    bench.edit_file(|settings| settings.picker.last_choice = true);
    bench.send(Message::SettingsChanged);
    bench.press(Surface::Picker, "browser:safari", &[]);
    bench.click(&["https://www.a.example/two"]);
    assert_eq!(bench.opened().len(), 2);
    assert_eq!(bench.for_return(), "Safari");
    assert_eq!(bench.note(), Some("You chose Safari here last time"));
    // A private window leaves no trace.
    bench.press(Surface::Picker, "browser:firefox/private", &[]);
    bench.click(&[A]);
    assert_eq!(bench.for_return(), "Safari");
    // Two sites at once start as usual, and the choice counts for both.
    bench.click(&[B]);
    assert_eq!(bench.for_return(), usual);
    bench.press(Surface::Picker, "browser:safari", &[]);
    bench.click(&[B]);
    assert_eq!(bench.for_return(), "Safari");
    bench.act(Surface::Picker, Action::Dismissed);
    // Another site starts as usual too.
    bench.click(&["https://c.example/"]);
    assert_eq!((bench.for_return(), bench.note()), (&*usual, None));
}

#[test]
fn the_choices_are_forgotten_with_the_option_and_with_the_history() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Prompt);
        settings.picker.last_choice = true;
        settings.history.keep = true;
    });
    let choose = |bench: &mut Bench| {
        bench.click(&[A]);
        bench.press(Surface::Picker, "browser:safari", &[]);
        assert!(bench.memory().contains("a.example"));
    };
    choose(&mut bench);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("last-choice", Change::Switched(false));
    assert!(!bench.memory().contains("a.example"));
    bench.set("last-choice", Change::Switched(true));

    choose(&mut bench);
    bench.press(Surface::TrayMenu, "history", &[]);
    bench.press(Surface::History, "clear", &[]);
    bench.press(Surface::History, "clear-all", &[]);
    assert!(!bench.memory().contains("a.example"));
}

#[test]
fn the_list_has_a_line_for_each_browser() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    let layout = |bench: &Bench| {
        let picker = bench.picker();
        let stays = picker.filter.as_ref().is_some_and(|filter| filter.stays);
        (picker.layout, stays)
    };
    assert_eq!(layout(&bench), (Shown::Row, false));
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(bench.row("names").enabled);
    bench.set("layout", Change::Chosen("list".into()));
    assert_eq!(bench.app.settings().picker.layout, Layout::List);
    bench.act(Surface::Picker, Action::Dismissed);
    bench.click(&[A]);
    assert_eq!(layout(&bench), (Shown::List, true));
    // A list is nothing but names.
    assert!(!bench.row("names").enabled);
    let entries = &bench.picker().entries;
    let profile = entries.iter().find(|entry| entry.badge.is_some());
    let profile = profile.expect("a profile of a browser");
    let browser = profile.detail.as_deref().expect("its browser");
    assert!(profile.label.starts_with(browser), "{profile:?}");
}

impl Bench {
    fn edit_link(&mut self, text: &str) {
        let typed = Change::Typed(text.to_owned());
        self.act(Surface::Picker, Action::Used("link".into(), typed));
    }

    fn action(&self, key: &str) -> Option<&viareto_ui_model::PickerAction> {
        let mut actions = self.picker().actions.iter();
        actions.find(|action| action.button.key.as_str() == key)
    }
}

#[test]
fn applying_an_edit_keeps_the_link_for_the_browser_choice() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    bench.edit_link(B);
    assert!(
        bench
            .action("apply-link")
            .is_some_and(|action| action.button.enabled)
    );
    bench.choose("apply-link");
    assert!(bench.opened().is_empty());
    assert!(bench.picker().edit.is_none());
    assert_eq!(bench.picker().link.as_deref(), Some(B));
    assert!(bench.action("apply-link").is_none());
    assert_eq!(
        bench.action("share").unwrap().share.as_deref(),
        Some(&[B.to_string()][..])
    );
    assert!(
        bench
            .picker()
            .always
            .as_ref()
            .unwrap()
            .check
            .label
            .ends_with("for a.example")
    );
    bench.choose("code");
    assert_eq!(bench.picker().code.as_ref().unwrap().text, B);
    bench.choose("edit-link");
    assert_eq!(bench.picker().edit.as_ref().unwrap().text, B);
    bench.edit_link("https://c.example/");
    bench.choose("cancel-edit");
    assert!(bench.picker().edit.is_none());
    assert_eq!(bench.picker().link.as_deref(), Some(B));
    assert!(bench.opened().is_empty());
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[B])]);
}

#[test]
fn applying_an_edit_does_not_change_a_second_arrival() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    bench.edit_link("http://different.example/");
    bench.click(&[B]);
    bench.choose("apply-link");
    assert!(bench.picker().edit.is_none());
    assert_eq!(
        bench.picker().link.as_deref(),
        Some("http://different.example/")
    );
    assert_eq!(bench.picker().sign.as_ref().unwrap().text, "Not encrypted");
    assert!(bench.opened().is_empty());
    bench.choose("browser:firefox");
    assert_eq!(bench.picker().link.as_deref(), Some(B));
    bench.choose("browser:chrome");
    assert_eq!(
        bench.opened(),
        [
            to("Firefox", &["http://different.example/"]),
            to("Chrome", &[B])
        ]
    );
}

#[test]
fn applying_an_edit_rejects_bad_addresses_but_cancel_still_works() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    for invalid in [
        "",
        "not a link",
        "javascript:alert(1)",
        "viareto:open?url=x",
    ] {
        bench.edit_link(invalid);
        assert!(
            bench
                .action("apply-link")
                .is_some_and(|a| !a.button.enabled)
        );
        assert!(bench.action("cancel-edit").unwrap().button.enabled);
        bench.choose("apply-link");
        assert_eq!(bench.picker().edit.as_ref().unwrap().text, invalid);
        assert!(bench.opened().is_empty());
    }
    bench.choose("cancel-edit");
    assert!(bench.picker().edit.is_none());
    assert_eq!(bench.picker().link.as_deref(), Some(A));
    assert!(bench.opened().is_empty());
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A])]);
}

#[test]
fn a_link_is_changed_before_it_opens() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Prompt);
        settings.history.keep = true;
    });
    bench.click(&["https://a.example/one?page=1"]);
    assert!(bench.picker().edit.is_none());
    bench.choose("edit-link");
    let edit = bench.picker().edit.as_ref().unwrap();
    assert_eq!(edit.text, "https://a.example/one?page=1");
    assert_eq!(edit.problem, None);

    bench.edit_link("https://staging.a.example/one?page=2");
    // The rule would still be about the site that the links come from.
    let always = bench.picker().always.as_ref().unwrap();
    assert!(always.check.label.ends_with("for a.example"));
    bench.choose("browser:firefox");
    let opened = ["https://staging.a.example/one?page=2"];
    assert_eq!(bench.opened(), [to("Firefox", &opened)]);
    let kept = viareto_core::history::read(bench.app.file.store()).unwrap();
    assert_eq!(kept[0].link.as_str(), opened[0]);

    // The next question is about its own link.
    bench.click(&[B]);
    assert!(bench.picker().edit.is_none());
}

#[test]
fn a_text_that_is_no_link_opens_nothing_and_says_why() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    for (text, problem) in [
        ("", "Type a link"),
        ("a.example/one", "Begin with https://"),
        ("a.example:8080/one", "Begin with https://"),
        ("localhost:3000", "Begin with https://"),
        ("192.0.2.1:80/one", "Begin with https://"),
        ("https:", "Begin with https://"),
        ("https://", "This is not a link"),
        (
            "javascript:alert(1)",
            "Viareto does not open javascript: links",
        ),
        (
            "viareto:open?url=x",
            "This is a command for Viareto and not a link",
        ),
    ] {
        bench.edit_link(text);
        let edit = bench.picker().edit.as_ref().unwrap();
        assert_eq!(edit.problem.as_deref(), Some(problem), "{text}");
        assert!(bench.picker().is_blocked());
        for key in ["browser:firefox", "browser:firefox/new-window", "copy"] {
            bench.choose(key);
        }
        assert!(
            bench.opened().is_empty() && bench.picker.is_some(),
            "{text}"
        );
        assert_eq!(*bench.system.clipboard.borrow(), None);
        for key in ["copy", "code"] {
            assert!(!bench.action(key).unwrap().button.enabled, "{text} {key}");
        }
        assert!(bench.action("cancel-edit").unwrap().button.enabled);
    }
    // A screen reader hears the first problem, and each refusal.
    let said = (Surface::Picker, "Type a link".to_owned());
    assert_eq!(bench.said[0], said);

    // Cancel brings the link back.
    bench.choose("cancel-edit");
    assert!(bench.picker().edit.is_none() && !bench.picker().is_blocked());
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A])]);
}

#[test]
fn copying_leaves_the_same_link_ready_to_open_or_cancel() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    let serial = bench.picker.as_ref().unwrap().serial;
    for _ in 0..2 {
        bench.choose("copy");
        assert_eq!(
            bench.system.clipboard.borrow_mut().take().as_deref(),
            Some(A)
        );
        assert_eq!(bench.picker.as_ref().unwrap().serial, serial);
        assert!(bench.opened().is_empty());
    }
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A])]);
    assert!(bench.picker.is_none());

    bench.click(&[B]);
    bench.choose("copy");
    assert_eq!(bench.system.clipboard.borrow().as_deref(), Some(B));
    bench.act(Surface::Picker, Action::Dismissed);
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened(), [to("Firefox", &[A])]);
}

#[test]
fn copying_editing_and_opening_keep_the_entire_long_address() {
    let mut bench = Bench::asking();
    let address = format!(
        "https://docs.example/plan?search={}#end",
        "abcd".repeat(1024)
    );
    let link = address.as_str();
    bench.click(&[link]);
    assert_eq!(bench.picker().link.as_deref(), Some(link));
    bench.choose("copy");
    assert_eq!(bench.system.clipboard.borrow().as_deref(), Some(link));
    assert!(bench.opened().is_empty());
    bench.choose("edit-link");
    assert_eq!(bench.picker().edit.as_ref().unwrap().text, link);
    bench.choose("cancel-edit");
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[link])]);
}

#[test]
fn the_changed_link_is_the_one_to_copy_and_to_share() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    bench.edit_link(B);
    let share = bench.action("share").unwrap().share.clone().unwrap();
    assert_eq!(share, [B]);
    bench.choose("code");
    assert_eq!(bench.picker().code.as_ref().unwrap().text, B);
    // Another link has another code.
    bench.edit_link(A);
    assert_eq!(bench.picker().code, None);
    bench.edit_link(B);
    bench.choose("copy");
    assert_eq!(bench.system.clipboard.borrow().as_deref(), Some(B));
    assert_eq!(bench.picker().edit.as_ref().unwrap().text, B);
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[B])]);
}

#[test]
fn a_link_that_comes_meanwhile_leaves_the_field_alone() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    bench.choose("edit-link");
    bench.edit_link("https://a.example/changed");
    bench.click(&[B]);
    let picker = bench.picker();
    assert!(picker.waiting.is_none());
    assert_eq!(
        picker.edit.as_ref().unwrap().text,
        "https://a.example/changed"
    );
    assert_eq!(bench.note(), Some("1 link more in the menu"));
    bench.choose("browser:firefox");
    // It is the next question by itself.
    assert_eq!(bench.picker().link.as_deref(), Some(B));
    bench.choose("browser:chrome");
    assert_eq!(
        bench.opened(),
        [
            to("Firefox", &["https://a.example/changed"]),
            to("Chrome", &[B])
        ]
    );

    // Escape gives up the changed one only.
    bench.click(&[A]);
    bench.choose("edit-link");
    bench.click(&[B]);
    bench.act(Surface::Picker, Action::Dismissed);
    assert_eq!(bench.picker().link.as_deref(), Some(B));
}

#[test]
fn a_link_that_is_not_encrypted_has_a_sign_and_a_word() {
    let mut bench = Bench::asking();
    for (link, word) in [
        ("http://a.example/", Some("Not encrypted")),
        ("https://a.example/", None),
        ("file:///Users/me/page.html", Some("On this computer")),
    ] {
        bench.click(&[link]);
        let sign = bench.picker().sign.as_ref();
        assert_eq!(sign.map(|sign| sign.text.as_str()), word, "{link}");
        bench.act(Surface::Picker, Action::Dismissed);
    }
    // The field shows what the link is now.
    bench.click(&["http://a.example/"]);
    bench.choose("edit-link");
    bench.edit_link("https://a.example/");
    assert!(bench.picker().sign.is_none());
    bench.act(Surface::Picker, Action::Dismissed);

    bench.click(&["http://a.example/", B]);
    let waiting = bench.picker().waiting.as_ref().unwrap();
    assert!(waiting.links[0].detail.ends_with("not encrypted"));
    assert!(!waiting.links[1].detail.contains("encrypted"));
}

#[test]
fn a_single_link_has_a_code_for_a_phone() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    // It takes a moment, so nothing makes it before somebody wants it.
    assert_eq!(bench.picker().code, None);
    bench.choose("code");
    let code = bench.picker().code.clone().unwrap();
    assert_eq!(code.dark.len(), code.side * code.side);
    assert_eq!((code.text.as_str(), code.beside.as_str()), (A, "code"));
    assert!(bench.opened().is_empty());
    // The user has closed it and wants it again.
    bench.choose("code");
    assert_ne!(bench.picker().code.as_ref().unwrap().turn, code.turn);

    bench.click(&[B]);
    for key in ["code", "edit-link"] {
        assert!(bench.action(key).is_none(), "{key}");
    }
    bench.act(Surface::Picker, Action::Dismissed);

    let mut bench = Bench::asking();
    bench.click(&[&format!("https://a.example/{}", "a".repeat(2000))]);
    let action = bench.action("code").unwrap();
    assert!(!action.button.enabled);
    assert_eq!(action.button.label, "Too Long for a QR Code");
}
