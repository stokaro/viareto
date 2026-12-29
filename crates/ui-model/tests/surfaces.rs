//! Every surface with its sample: complete, drawable and safe from late
//! events.

#![cfg(feature = "samples")]

use viareto_ui_model::{
    Accepts, Action, Button, ButtonRole, Change, Content, Control, Dialog, Event, Form, Frame,
    Item, Items, Key, Modifier, Page, Problem, Refused, Row, Screen, Section, Surface, Time, audit,
    samples,
};

fn screen(surface: Surface) -> Screen {
    Screen::new(surface, samples::content(surface)).unwrap()
}

fn used(screen: &Screen, key: impl Into<Key>, change: Change) -> Event {
    Event {
        surface: screen.frame().surface,
        serial: screen.frame().serial,
        action: Action::Used(key.into(), change),
    }
}

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

/// Something the user can do with a control, if it takes anything.
fn change_for(accepts: Accepts<'_>) -> Option<Change> {
    Some(match accepts {
        Accepts::Nothing => return None,
        Accepts::Press => Change::Pressed(vec![Modifier::Alt]),
        Accepts::Switch => Change::Switched(true),
        Accepts::Text => Change::Typed("text".into()),
        Accepts::Time => Change::Timed(Time {
            hour: 23,
            minute: 59,
        }),
        Accepts::Choice(options) => {
            let option = options.iter().find(|option| option.enabled);
            Change::Chosen(option?.key.clone())
        }
        Accepts::Shortcut => Change::Recorded(None),
        Accepts::Items(items) => Change::Selected(vec![items.items.first()?.key.clone()]),
        Accepts::Records(table) => {
            Change::Opened(table.groups.first()?.records.first()?.key.clone())
        }
        Accepts::Files => Change::Files(vec!["/tmp/rules".into()]),
    })
}

#[test]
fn only_an_open_picker_can_lose_focus() {
    for surface in Surface::ALL {
        let open = screen(surface);
        let lost = Event {
            surface,
            serial: open.frame().serial,
            action: Action::FocusLost,
        };
        if surface == Surface::Picker {
            assert_eq!(open.check(&lost), Ok(()));
            assert_eq!(screen(surface).check(&lost), Err(Refused::Late));
        } else {
            assert_eq!(open.check(&lost), Err(Refused::OtherSurface));
        }
    }
}

#[test]
fn every_surface_can_be_drawn_and_read_out() {
    for surface in Surface::ALL {
        assert_eq!(audit(screen(surface).frame()), [], "{}", surface.name());
    }
    for (surface, dialog) in samples::dialogs() {
        let mut screen = screen(surface);
        let content = samples::content(surface);
        let frame = screen.update(content, Some(dialog)).unwrap();
        assert_eq!(audit(frame), [], "a dialog of {}", surface.name());
    }
}

#[test]
fn every_control_takes_its_event_until_the_surface_changes() {
    for surface in Surface::ALL {
        let mut screen = screen(surface);
        let events: Vec<Event> = screen
            .frame()
            .parts()
            .iter()
            .filter(|part| part.enabled)
            .filter_map(|part| Some(used(&screen, part.key.clone(), change_for(part.accepts)?)))
            .collect();
        assert!(!events.is_empty(), "{}", surface.name());
        for event in &events {
            assert_eq!(screen.check(event), Ok(()), "{event:?}");
        }
        // The same state is nothing new to draw, and events still count.
        let old = screen.frame().content.clone();
        assert!(screen.update(old.clone(), None).is_none());
        assert_eq!(screen.check(&events[0]), Ok(()));

        let mut new = old;
        match &mut new {
            Content::Tray(tray) => tray.label.push('!'),
            Content::Picker(picker) => picker.label.push('!'),
            Content::Form(form) => form.title.push('!'),
            Content::Table(table) => table.title.push('!'),
        }
        assert!(screen.update(new, None).is_some());
        // New lines come into the log all the time.
        let expected = match surface {
            Surface::Log | Surface::Picker | Surface::Waiting => Ok(()),
            _ => Err(Refused::Late),
        };
        for event in &events {
            assert_eq!(screen.check(event), expected, "{event:?}");
        }
    }
}

#[test]
fn an_event_from_an_earlier_log_does_not_count() {
    let closed = screen(Surface::Log);
    let late = used(&closed, "clear-log", pressed());
    assert_eq!(closed.check(&late), Ok(()));
    let mut open = screen(Surface::Log);
    assert_eq!(open.check(&late), Err(Refused::Late));
    // Nor does one for a button that has been disabled since.
    let early = used(&open, "clear-log", pressed());
    let Content::Table(mut table) = open.frame().content.clone() else {
        panic!("the log is a table");
    };
    for button in &mut table.buttons {
        button.enabled = false;
    }
    assert!(open.update(Content::Table(table), None).is_some());
    let refused = Refused::Disabled("clear-log".into());
    assert_eq!(open.check(&early), Err(refused));
}

#[test]
fn a_window_that_opens_again_takes_no_event_of_the_closed_one() {
    let closed = screen(Surface::Picker);
    let late = used(&closed, "firefox", pressed());
    let open = screen(Surface::Picker);
    assert_eq!(open.frame().content, closed.frame().content);
    assert_eq!(open.check(&late), Err(Refused::Late));
}

#[test]
fn an_event_must_fit_its_control() {
    let settings = screen(Surface::Settings);
    let check = |key: &str, change: Change| settings.check(&used(&settings, key, change));
    assert_eq!(check("clean", Change::Switched(false)), Ok(()));
    assert_eq!(
        check("clean", Change::Typed("no".into())),
        Err(Refused::Unfit("clean".into()))
    );
    assert_eq!(
        check("primary", Change::Chosen("gone".into())),
        Err(Refused::Unfit("primary".into()))
    );
    assert_eq!(
        check("no-such-control", pressed()),
        Err(Refused::UnknownKey("no-such-control".into()))
    );
    let moved = |item: &str, before: Option<&str>| Change::Moved {
        item: item.into(),
        before: before.map(Key::from),
    };
    assert_eq!(
        check("shown", moved("shown/chrome:work", Some("shown/firefox"))),
        Ok(())
    );
    assert_eq!(check("shown", moved("shown/firefox", None)), Ok(()));
    assert!(check("shown", moved("gone", None)).is_err());
    // The browsers are found, so they can be hidden and not removed.
    assert!(check("shown", Change::Removed(vec!["shown/firefox".into()])).is_err());
    assert_eq!(
        check("rule-list", Change::Removed(vec!["rule/wiki".into()])),
        Ok(())
    );
    assert!(check("rule-list", Change::Removed(Vec::new())).is_err());

    let editor = screen(Surface::RuleEditor);
    assert_eq!(
        editor.check(&used(&editor, "rule-script-edit", pressed())),
        Err(Refused::Disabled("rule-script-edit".into()))
    );
    let mut other = used(&editor, "save", pressed());
    other.surface = Surface::ScriptEditor;
    assert_eq!(editor.check(&other), Err(Refused::OtherSurface));
}

#[test]
fn a_dialog_covers_the_window() {
    for (surface, dialog) in samples::dialogs() {
        let mut screen = screen(surface);
        let covered = screen.frame().parts()[0].key.clone();
        screen
            .update(samples::content(surface), Some(dialog))
            .unwrap();
        assert_eq!(
            screen.check(&used(&screen, covered.clone(), pressed())),
            Err(Refused::Covered(covered))
        );
        let front: Vec<Event> = screen
            .frame()
            .parts()
            .iter()
            .filter(|part| part.in_dialog)
            .filter_map(|part| Some(used(&screen, part.key.clone(), change_for(part.accepts)?)))
            .collect();
        assert!(!front.is_empty());
        for event in front {
            assert_eq!(screen.check(&event), Ok(()), "{event:?}");
        }
        let dismissed = Event {
            surface,
            serial: screen.frame().serial,
            action: Action::Dismissed,
        };
        assert_eq!(screen.check(&dismissed), Ok(()));
    }
}

#[test]
fn a_surface_takes_only_its_own_kind_of_content() {
    let content = samples::content(Surface::Picker);
    assert!(Screen::new(Surface::Settings, content.clone()).is_none());
    let mut settings = screen(Surface::Settings);
    assert!(settings.update(content, None).is_none());
    assert!(matches!(settings.frame().content, Content::Form(_)));
}

/// The problems of a window with these rows and buttons.
fn problems(rows: Vec<Row>, buttons: Vec<Button>) -> Vec<Problem> {
    let form = Form {
        title: "Window".into(),
        pages: vec![Page::new("page", "Page", vec![Section::new(rows)])],
        page: "page".into(),
        search: None,
        buttons,
        reveal: None,
    };
    audit(
        Screen::new(Surface::Settings, Content::Form(form))
            .unwrap()
            .frame(),
    )
}

#[test]
fn the_audit_finds_what_cannot_be_drawn_or_read_out() {
    let switch = |key: &str, label: &str| Row::new(key, label, Control::Switch(true));
    assert_eq!(
        problems(vec![switch("", "Label")], vec![]),
        [Problem::NoKey("Label".into())]
    );
    assert_eq!(
        problems(vec![switch("a", " ")], vec![]),
        [Problem::NoLabel("a".into())]
    );
    assert_eq!(
        problems(vec![switch("a", "A")], vec![Button::new("a", "B")]),
        [Problem::KeyTwice("a".into())]
    );
    let choice = Control::Choice {
        options: Vec::new(),
        chosen: Some("x".into()),
    };
    assert_eq!(
        problems(vec![Row::new("a", "A", choice)], vec![]),
        [Problem::NotThere {
            at: "a".into(),
            key: "x".into()
        }]
    );
    let mut item = Item::new("item", "Item");
    item.rows = vec![Row::new("inner", "Inner", Control::Items(Items::default()))];
    let outer = Control::Items(Items {
        items: vec![item],
        ..Items::default()
    });
    assert_eq!(
        problems(vec![Row::new("outer", "Outer", outer)], vec![]),
        [Problem::NestedList("inner".into())]
    );
    let default = |key: &str| Button::new(key, "OK").role(ButtonRole::Default);
    assert_eq!(
        problems(vec![], vec![default("a"), default("b")]),
        [Problem::RoleTwice("b".into())]
    );
}

#[test]
fn lines_are_copied_everywhere_and_removed_where_the_list_allows_it() {
    let lines = |key: &str| vec![Key::new(key)];
    let check = |surface: Surface, key: &str, change: Change| {
        let screen = screen(surface);
        screen.check(&used(&screen, key, change))
    };
    let unfit = |key: &str| Err(Refused::Unfit(key.into()));
    let removed = |key: &str| Change::Removed(lines(key));
    let copied = |key: &str| Change::Copied(lines(key));
    assert_eq!(
        check(Surface::History, "opened", removed("opened/0")),
        Ok(())
    );
    assert_eq!(
        check(Surface::Log, "events", removed("event/0")),
        unfit("events")
    );
    assert_eq!(check(Surface::Log, "events", copied("event/0")), Ok(()));
    assert_eq!(
        check(Surface::Log, "events", copied("event/99")),
        unfit("events")
    );
    let nothing = Change::Copied(Vec::new());
    assert_eq!(check(Surface::Log, "events", nothing), unfit("events"));
}

#[test]
fn the_audit_reads_every_kind_of_surface() {
    let broken = |surface: Surface, change: &dyn Fn(&mut Content)| {
        let mut content = samples::content(surface);
        change(&mut content);
        audit(Screen::new(surface, content).unwrap().frame())
    };
    let picker = broken(Surface::Picker, &|content| {
        if let Content::Picker(picker) = content {
            picker.entries[1].letter = Some('F');
            picker.focus = Some("gone".into());
        }
    });
    assert_eq!(picker.len(), 2, "{picker:?}");
    assert!(picker.contains(&Problem::HintTwice('F')), "{picker:?}");
    let warning = broken(Surface::Settings, &|content| {
        if let Content::Form(form) = content
            && let Control::Note { spoken, .. } = &mut form.pages[0].sections[0].rows[0].control
        {
            *spoken = None;
        }
    });
    assert_eq!(
        warning,
        [Problem::NoLabel("the sign of not-default".into())]
    );
    let table = broken(Surface::History, &|content| {
        if let Content::Table(table) = content {
            table.columns.pop();
        }
    });
    assert_eq!(table[0], Problem::Cells("opened/0".into()));
    let log = broken(Surface::Log, &|content| {
        if let Content::Table(table) = content
            && let Control::Note { buttons, .. } = &mut table.notes[0].control
        {
            buttons.push(Button::new("more", "More"));
        }
    });
    assert_eq!(log, [Problem::Note("log-note".into())]);
    let tray = broken(Surface::TrayMenu, &|content| {
        if let Content::Tray(tray) = content {
            tray.label.clear();
        }
    });
    assert_eq!(tray, [Problem::NoLabel("the tray icon".into())]);
}

#[test]
fn a_problem_of_a_dialog_is_found() {
    let mut screen = screen(Surface::Settings);
    let mut dialogs = samples::dialogs();
    let (_, Dialog::Alert(alert)) = &mut dialogs[0] else {
        panic!("the first sample is an alert");
    };
    alert.buttons[1].label.clear();
    let frame: &Frame = screen
        .update(
            samples::content(Surface::Settings),
            Some(dialogs.remove(0).1),
        )
        .unwrap();
    assert_eq!(audit(frame), [Problem::NoLabel("confirm".into())]);
}

#[test]
fn a_picture_has_the_name_of_what_it_shows() {
    let place = |surface, part| samples::picture(surface, "linux-gnome", part, "dark");
    for (surface, part, name) in [
        (
            Surface::Settings,
            "general",
            "settings/linux-gnome-general-dark.png",
        ),
        (Surface::RuleEditor, "", "rules/linux-gnome-editor-dark.png"),
        (Surface::Log, "", "log/linux-gnome-list-dark.png"),
        (Surface::Welcome, "", "welcome/linux-gnome-dark.png"),
    ] {
        assert_eq!(place(surface, part), std::path::Path::new(name));
    }
}
