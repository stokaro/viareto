//! A window sees only the page it is drawing and an opaque number. The
//! application owns the settings and checks each event against its screen.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};
use viareto_ui_model::{
    Action, Badge, Button, ButtonLook, ButtonRole, Change, Choice, Content, Control, Dialog, Entry,
    Event, Extent, FileUse, Form, Frame, Icon, Items, Key, Room, Row, Section, Serial, Signal,
    Size, Surface, Symbol, Table, TextKind, Time, Tone,
};

use crate::keys;
use crate::picker::Panel;

#[derive(Default)]
pub(crate) struct Views {
    // Decimal strings cross the QML boundary without rounding to a JS number.
    next: u64,
    shown: HashMap<Surface, Shown>,
    sizes: HashMap<Surface, Extent>,
}

struct Shown {
    ticket: String,
    serial: Serial,
    search: Option<Form>,
    panel: Option<Box<Panel>>,
}

impl Views {
    pub(crate) fn sizes(&mut self, sizes: &[(Surface, Extent)]) {
        self.sizes = sizes.iter().copied().collect();
    }

    pub(crate) fn resized(&mut self, ticket: &str, width: i32, height: i32) -> Option<Signal> {
        let (surface, _) = self.lookup(ticket)?;
        if matches!(surface, Surface::Picker | Surface::TrayMenu) || width < 1 || height < 1 {
            return None;
        }
        let size = Extent {
            width: width as u32,
            height: height as u32,
        };
        (self.sizes.insert(surface, size) != Some(size)).then_some(Signal::Sized(surface, size))
    }

    pub(crate) fn draw(&mut self, frame: &Frame) -> Option<Value> {
        let old = self.shown.remove(&frame.surface);
        if !frame.surface.shows(&frame.content) {
            return None;
        }
        let mut panel = None;
        let (mut data, search) = match &frame.content {
            Content::Form(form) => (page(form)?, form.search.as_ref().map(|_| form.clone())),
            Content::Table(list) => (table(list), None),
            Content::Picker(description) => {
                let previous = old.as_ref().and_then(|shown| shown.panel.as_deref());
                let (next, data) = Panel::draw(description, previous);
                panel = Some(Box::new(next));
                (data, None)
            }
            Content::Tray(tray) => (
                json!({
                    "kind":"tray", "visible": tray.visible, "title":tray.label,
                    "entries":menu(&tray.entries), "buttons":[],
                }),
                None,
            ),
        };
        self.next += 1;
        let ticket = self.next.to_string();
        data["ticket"] = json!(ticket);
        data["surface"] = json!(frame.surface.name());
        data["rtl"] = json!(frame.is_rtl);
        // Asking for a frame already on the screen brings it forward.
        // An update to the contents leaves the other window in front.
        data["present"] = json!(
            old.as_ref()
                .is_none_or(|shown| shown.serial == frame.serial)
        );
        if old.is_none()
            && matches!(frame.content, Content::Form(_) | Content::Table(_))
            && let Some(size) = self.sizes.get(&frame.surface)
        {
            data["extent"] = json!({"width": size.width, "height": size.height});
        }
        data["dialog"] = frame.dialog.as_ref().map_or(Value::Null, dialog);
        self.shown.insert(
            frame.surface,
            Shown {
                ticket,
                serial: frame.serial,
                search,
                panel,
            },
        );
        Some(data)
    }

    // A panel sends action keys, never indices. Screen::check will
    // also refuse a command that the application has since disabled.
    #[cfg(feature = "qt")]
    pub(crate) fn tray_command(
        &self,
        key: Key,
        held: Vec<viareto_ui_model::Modifier>,
    ) -> Option<Event> {
        let surface = Surface::TrayMenu;
        let serial = self.shown.get(&surface)?.serial;
        Some(Event {
            surface,
            serial,
            action: Action::Used(key, Change::Pressed(held)),
        })
    }

    pub(crate) fn hide(&mut self, surface: Surface) {
        self.shown.remove(&surface);
    }

    fn lookup(&self, ticket: &str) -> Option<(Surface, &Shown)> {
        self.shown
            .iter()
            .find(|(_, shown)| shown.ticket == ticket)
            .map(|(key, shown)| (*key, shown))
    }

    pub(crate) fn navigate(&mut self, ticket: &str, input: &str) -> Option<Value> {
        let view = self.shown.get_mut(&Surface::Picker)?;
        if view.ticket != ticket {
            return None;
        }
        let panel = view.panel.as_mut()?;
        Some(panel.input(&serde_json::from_str(input).ok()?))
    }

    pub(crate) fn find(&self, ticket: &str, term: &str) -> Vec<Value> {
        let Some(form) = self.lookup(ticket).and_then(|(_, s)| s.search.as_ref()) else {
            return Vec::new();
        };
        form.find(term)
            .into_iter()
            .map(|found| {
                json!({
                    "key": found.row.key.as_str(), "label": found.row.label,
                    "page": found.page.key.as_str(), "heading": found.page.label,
                })
            })
            .collect()
    }

    /// Reject events from a view that has since been replaced. In particular,
    /// never stamp an old click with the new page's serial.
    pub(crate) fn event(&self, answer: &str) -> Option<Event> {
        let data: Value = serde_json::from_str(answer).ok()?;
        let (surface, shown) = self.lookup(data["ticket"].as_str()?)?;
        let action = match data["action"].as_str()? {
            "close" => Action::Dismissed,
            operation => {
                let key = Key::from(data["key"].as_str()?);
                Action::Used(key, change(operation, &data["value"])?)
            }
        };
        Some(Event {
            surface,
            serial: shown.serial,
            action,
        })
    }
}

fn change(operation: &str, value: &Value) -> Option<Change> {
    let list = || {
        value
            .as_array()?
            .iter()
            .map(|s| Some(Key::from(s.as_str()?)))
            .collect::<Option<Vec<_>>>()
    };
    Some(match operation {
        "press" => Change::Pressed(keys::held(value)),
        "toggle" => Change::Switched(value.as_bool()?),
        "choose" => Change::Chosen(Key::from(value.as_str()?)),
        "type" => Change::Typed(value.as_str()?.to_owned()),
        "time" => {
            let time = value.as_u64().filter(|n| *n < 24 * 60)?;
            Change::Timed(Time {
                hour: u8::try_from(time / 60).ok()?,
                minute: u8::try_from(time % 60).ok()?,
            })
        }
        "clear" => Change::Recorded(None),
        "record" => Change::Recorded(Some(keys::recorded(value)?)),
        "select" => Change::Selected(list()?),
        "copy" => Change::Copied(list()?),
        "remove" => Change::Removed(list()?),
        "open" => Change::Opened(Key::from(value.as_str()?)),
        "move" => Change::Moved {
            item: Key::from(value["item"].as_str()?),
            before: match &value["before"] {
                Value::Null => None,
                other => Some(Key::from(other.as_str()?)),
            },
        },
        "file" => {
            let path = PathBuf::from(value.as_str()?);
            if !path.is_absolute()
                || value.as_str()?.contains('\0')
                || value.as_str()?.starts_with("//")
            {
                return None;
            }
            Change::Files(vec![path.into()])
        }
        _ => return None,
    })
}

fn table(description: &Table) -> Value {
    let columns: Vec<_> = description
        .columns
        .iter()
        .map(|column| {
            let example = match &column.room {
                Room::For(sample) => Some(sample),
                Room::Rest => None,
            };
            json!({"label":column.label, "example":example})
        })
        .collect();
    let mut rows = Vec::new();
    for group in &description.groups {
        if group.records.is_empty() {
            continue;
        }
        if let Some(heading) = &group.label {
            rows.push(json!({"heading":heading}));
        }
        for record in &group.records {
            let cells: Vec<_> = record
                .cells
                .iter()
                .map(|cell| {
                    json!({
                        "text":cell.text, "icon":icon(cell.icon.as_ref()), "tone":tone(cell.tone),
                    })
                })
                .collect();
            rows.push(json!({
                "key":record.key.as_str(), "label":record.label,
                "cells":cells, "menu":menu(&record.menu),
            }));
        }
    }
    let fields = |rows: &[Row]| rows.iter().map(row).collect::<Vec<_>>();
    json!({
        "kind":"table", "title":description.title, "key":description.key.as_str(),
        "label":description.label, "columns":columns, "lines":rows,
        "empty":description.empty, "tools":fields(&description.tools),
        "notes":fields(&description.notes), "buttons":buttons(&description.buttons),
        "selected":description.selected.iter().map(Key::as_str).collect::<Vec<_>>(),
        "removes":description.removes, "follows":description.follows,
    })
}

fn page(form: &Form) -> Option<Value> {
    let current = form.pages.iter().find(|p| p.key == form.page)?;
    let tabs: Vec<_> = form
        .pages
        .iter()
        .map(|p| {
            json!({
                "key": p.key.as_str(), "label": p.label, "icon": icon(p.icon.as_ref()),
            })
        })
        .collect();
    let search = form
        .search
        .as_ref()
        .map(|s| json!({"label":s.label,"empty":s.empty}));
    let reveal = form.reveal.as_ref().map(|r| {
        json!({
            "rows": r.rows.iter().map(Key::as_str).collect::<Vec<_>>(), "turn": r.turn.to_string(),
        })
    });
    Some(json!({
        "title": form.title, "search": search, "reveal": reveal,
        "pages": tabs, "page": current.key.as_str(), "heading": current.label,
        "sections": sections(&current.sections), "buttons": buttons(&form.buttons),
    }))
}

fn sections(groups: &[Section]) -> Vec<Value> {
    groups
        .iter()
        .map(|section| {
            json!({
                "title": section.title, "note": section.note,
                "rows": section.rows.iter().map(row).collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn dialog(dialog: &Dialog) -> Value {
    match dialog {
        Dialog::Alert(alert) => json!({
            "kind": "alert", "title": alert.title, "text": alert.text,
            "tone": tone(alert.tone), "buttons": buttons(&alert.buttons),
        }),
        Dialog::Sheet(sheet) => json!({
            "kind": "sheet", "title": sheet.title, "sections": sections(&sheet.sections),
            "buttons": buttons(&sheet.buttons),
        }),
        Dialog::File(file) => {
            let filters: Vec<_> = file
                .kinds
                .iter()
                .map(|kind| {
                    let suffixes: Vec<_> = kind
                        .extensions
                        .iter()
                        .map(|ext| format!("*.{ext}"))
                        .collect();
                    format!("{} ({})", kind.label, suffixes.join(" "))
                })
                .collect();
            let (purpose, name) = match &file.purpose {
                FileUse::Open => ("open", ""),
                FileUse::App => ("app", ""),
                FileUse::Save { name } => ("save", name.as_str()),
                FileUse::Folder { .. } => ("folder", ""),
            };
            #[cfg(feature = "qt")]
            let apps = if file.purpose == FileUse::App {
                crate::applications::list()
            } else {
                Vec::new()
            };
            #[cfg(not(feature = "qt"))]
            let apps: Vec<Value> = Vec::new();
            json!({
                "kind": "file", "title": file.title, "key": file.key.as_str(), "apps":apps,
                "accept": file.accept, "purpose": purpose, "name": name, "filters": filters,
            })
        }
    }
}

fn items(list: &Items) -> Value {
    let lines: Vec<_> = list.items.iter().map(|item| json!({
        "key":item.key.as_str(), "label":item.label, "detail": item.detail,
        "problem":item.problem, "icon":icon(item.icon.as_ref()), "badge":badge(item.badge.as_ref()),
        "rows":item.rows.iter().map(row).collect::<Vec<_>>(), "menu":menu(&item.menu),
    })).collect();
    json!({
        "kind":"items", "lines":lines, "empty":list.empty, "remove":list.remove,
        "selected":list.selected.iter().map(Key::as_str).collect::<Vec<_>>(),
        "reorder": list.reorder.as_ref().map(|r|json!({"up":r.up,"down":r.down})),
        "buttons":buttons(&list.buttons),
    })
}

pub(crate) fn menu(entries: &[Entry]) -> Vec<Value> {
    entries.iter().map(|entry| match entry {
        Entry::Command(c) => json!({
            "kind":"command", "key": c.key.as_str(), "label":c.label,
            "checked":c.checked, "enabled":c.enabled, "icon":icon(c.icon.as_ref()),
            "sequence":c.shortcut.as_ref().map(keys::sequence), "badge":badge(c.badge.as_ref()),
            "alternate":c.alternate.as_ref().filter(|a| a.modifier == viareto_ui_model::Modifier::Alt)
                .map(|a| &a.label),
        }),
        Entry::Submenu(sub) => json!({
            "kind":"submenu","label":sub.label, "enabled":sub.enabled, "icon":icon(sub.icon.as_ref()),
            "items":menu(&sub.entries),
        }),
        Entry::Heading(label) => json!({"kind":"heading","label":label}),
        Entry::Separator => json!({"kind":"separator"}),
    }).collect()
}

pub(crate) fn badge(badge: Option<&Badge>) -> Value {
    match badge {
        Some(Badge::Picture(picture)) => json!({"icon":icon(Some(picture))}),
        Some(Badge::Initials(name)) => json!({"label":name}),
        Some(Badge::Colored(name, [r, g, b])) => {
            json!({"label":name, "color":format!("#{r:02x}{g:02x}{b:02x}")})
        }
        None => Value::Null,
    }
}

fn row(row: &Row) -> Value {
    let field = match &row.control {
        Control::Text(description) => {
            let (kind, lines) = match description.kind {
                TextKind::Letter => ("letter", 1),
                TextKind::Line => ("line", 1),
                TextKind::Search => ("search", 1),
                TextKind::Lines(size) => ("lines", height(size)),
                TextKind::Code(size) => ("code", height(size)),
            };
            json!({
                "kind": kind, "value": description.text, "example": description.example, "lines":lines,
            })
        }
        Control::Time(t) => {
            json!({"kind":"time","minutes":u16::from(t.hour) * 60 + u16::from(t.minute)})
        }
        Control::Shortcut(s) => json!({
            "kind":"record", "sequence":s.shortcut.as_ref().map(keys::sequence),
            "empty":s.empty, "waiting":s.waiting, "clear":s.clear,
        }),
        Control::Items(list) => items(list),
        Control::Switch(on) => json!({"kind":"toggle","on":on}),
        Control::Choice { options, chosen } => {
            let values: Vec<_> = options.iter().map(option).collect();
            let index = options
                .iter()
                .position(|choice| chosen.as_ref() == Some(&choice.key));
            json!({"kind":"choice","options":values,"index":index})
        }
        Control::Note {
            tone: kind,
            spoken,
            text,
            buttons: actions,
        } => json!({
            "kind": "note", "tone": tone(*kind), "spoken": spoken,
            "text": text, "buttons": buttons(actions),
        }),
        Control::Value {
            text,
            tone: kind,
            code,
        } => json!({
            "kind":"value","text":text,"tone":tone(*kind),"code":code,
        }),
        Control::Buttons(actions) => json!({"kind":"buttons","buttons":buttons(actions)}),
    };
    json!({
        "key": row.key.as_str(), "label": row.label, "help": row.help, "problem": row.problem,
        "enabled": row.enabled, "managed": row.is_managed, "field": field,
    })
}

fn height(size: Size) -> u8 {
    match size {
        Size::Small => 3,
        Size::Medium => 5,
        Size::Large => 9,
    }
}

fn option(choice: &Choice) -> Value {
    json!({
        "key": choice.key.as_str(), "label": choice.label,
        "enabled": choice.enabled, "icon": icon(choice.icon.as_ref()),
        "group": choice.group, "badge": badge(choice.badge.as_ref()),
    })
}

pub(crate) fn tone(tone: Tone) -> &'static str {
    match tone {
        Tone::Plain => "",
        Tone::Secondary => "secondary",
        Tone::Success => "dialog-positive",
        Tone::Info => "dialog-information",
        Tone::Warning => "dialog-warning",
        Tone::Error => "dialog-error",
    }
}

pub(crate) fn buttons(buttons: &[Button]) -> Vec<Value> {
    buttons
        .iter()
        .map(|b| {
            json!({
                "key": b.key.as_str(), "label": b.label, "enabled": b.enabled,
                "icon": icon(b.icon.as_ref()), "link": b.look == ButtonLook::Link,
                "primary": b.role == ButtonRole::Default, "cancel":b.role == ButtonRole::Cancel,
                "destructive": b.role == ButtonRole::Destructive,
                "onlyIcon": b.look == ButtonLook::Icon, "sequence":b.shortcut.as_ref().map(keys::sequence),
            })
        })
        .collect()
}

pub(crate) fn icon(icon: Option<&Icon>) -> String {
    match icon {
        Some(Icon::Symbol(symbol)) => match symbol {
            Symbol::Settings => "configure",
            Symbol::Browser => "internet-web-browser",
            Symbol::Ask => "help-contextual",
            Symbol::Link => "insert-link",
            Symbol::App => "applications-all",
            Symbol::Rule => "view-filter",
            Symbol::Mode => "preferences-activities",
            Symbol::Keyboard => "preferences-desktop-keyboard",
            Symbol::Diagnostics => "tools-report-bug",
            Symbol::Advanced => "configure",
            Symbol::Add => "list-add",
            Symbol::Remove => "list-remove",
            Symbol::Edit => "document-edit",
            Symbol::Duplicate => "edit-duplicate",
            Symbol::Copy => "edit-copy",
            Symbol::Share => "document-share",
            Symbol::Open => "document-open",
            Symbol::PrivateWindow => "view-private",
            Symbol::NewWindow => "window-new",
            Symbol::Script => "text-x-script",
            Symbol::QrCode => "view-barcode-qr",
            Symbol::History => "view-history",
            Symbol::Log => "text-x-log",
            Symbol::Info => "dialog-information",
            Symbol::Success => "dialog-positive",
            Symbol::Warning => "dialog-warning",
            Symbol::Error => "dialog-error",
            Symbol::Managed => "object-locked",
            Symbol::Nothing => "",
        }
        .to_owned(),
        #[cfg(feature = "qt")]
        Some(Icon::App { path, .. }) => crate::applications::icon(path),
        #[cfg(feature = "qt")]
        Some(Icon::File(path)) => crate::applications::file(path),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_ui_model::{Screen, samples};

    fn sample(surface: Surface) -> Screen {
        Screen::new(surface, samples::content(surface)).unwrap()
    }

    #[test]
    fn every_form_keeps_the_rows_of_its_page_in_order() {
        let mut views = Views::default();
        for surface in [
            Surface::Welcome,
            Surface::Settings,
            Surface::Waiting,
            Surface::RuleEditor,
            Surface::ScriptEditor,
        ] {
            let mut frame = sample(surface).frame().clone();
            let Content::Form(form) = &frame.content else {
                unreachable!()
            };
            for page in &form.clone().pages {
                let Content::Form(current) = &mut frame.content else {
                    unreachable!()
                };
                current.page = page.key.clone();
                let data = views.draw(&frame).unwrap();
                assert_eq!(data["page"], page.key.as_str());
                let sections = data["sections"].as_array().unwrap();
                assert_eq!(sections.len(), page.sections.len());
                for (group, actual) in page.sections.iter().zip(sections) {
                    let rows = actual["rows"].as_array().unwrap();
                    assert_eq!(rows.len(), group.rows.len());
                    for (row, field) in group.rows.iter().zip(rows) {
                        assert_eq!(field["key"], row.key.as_str());
                        assert_eq!(field["label"], row.label);
                        assert_eq!(field["enabled"], row.enabled);
                    }
                }
            }
        }
    }

    #[test]
    fn headings_have_no_record_key_and_only_history_removes_records() {
        for surface in [Surface::History, Surface::Log] {
            let mut screen = sample(surface);
            let Content::Table(mut list) = screen.frame().content.clone() else {
                unreachable!()
            };
            let last = list.groups[0].records.pop().unwrap();
            let key = last.key.clone();
            list.groups.push(viareto_ui_model::Group {
                label: Some("Nothing here".into()),
                records: vec![],
            });
            list.groups.push(viareto_ui_model::Group {
                label: Some("Earlier".into()),
                records: vec![last],
            });
            let expected: Vec<_> = list
                .groups
                .iter()
                .flat_map(|group| &group.records)
                .map(|record| record.key.as_str().to_owned())
                .collect();
            let mut views = Views::default();
            let data = views
                .draw(screen.update(Content::Table(list), None).unwrap())
                .unwrap();
            let rows = data["lines"].as_array().unwrap();
            let keys: Vec<_> = rows.iter().filter_map(|row| row["key"].as_str()).collect();
            assert_eq!(keys, expected);
            let headings: Vec<_> = rows
                .iter()
                .filter_map(|row| row["heading"].as_str())
                .collect();
            assert_eq!(headings.len(), 2);
            assert_eq!(headings[1], "Earlier");
            assert_eq!(data["removes"], surface == Surface::History);
            assert_eq!(data["follows"], surface == Surface::Log);
            for (operation, value, allowed) in [
                ("select", json!([key.as_str()]), true),
                ("copy", json!([key.as_str()]), true),
                ("open", json!(key.as_str()), true),
                ("remove", json!([key.as_str()]), surface == Surface::History),
                ("copy", json!(["Earlier"]), false),
                ("open", json!("expired"), false),
            ] {
                let event = views.event(&json!({
                    "ticket": data["ticket"], "action":operation, "key":data["key"], "value":value,
                }).to_string()).unwrap();
                assert_eq!(
                    screen.check(&event).is_ok(),
                    allowed,
                    "{surface:?} {operation}"
                );
            }
        }
    }

    #[test]
    fn settings_search_belongs_to_the_frame_with_the_matching_rows() {
        let screen = sample(Surface::Settings);
        let mut views = Views::default();
        let data = views.draw(screen.frame()).unwrap();
        let ticket = data["ticket"].as_str().unwrap();
        let found = views.find(ticket, "primary browser");
        assert!(
            found
                .iter()
                .any(|entry| entry["key"] == "primary" && entry["page"] == "browsers")
        );
        assert!(views.find(ticket, "no such name in settings").is_empty());
        views.hide(Surface::Settings);
        assert!(views.find(ticket, "primary browser").is_empty());
        let next = views.draw(sample(Surface::Welcome).frame()).unwrap();
        assert!(
            views
                .find(next["ticket"].as_str().unwrap(), "primary browser")
                .is_empty()
        );
    }

    #[test]
    fn every_dialog_covers_the_underlying_controls() {
        let mut views = Views::default();
        for (surface, question) in samples::dialogs() {
            let mut screen = sample(surface);
            let body = screen.frame().content.clone();
            let frame = screen.update(body, Some(question.clone())).unwrap();
            let data = views.draw(frame).unwrap();
            let modal = &data["dialog"];
            let answer =
                |operation: &str, key: &str, value: &Value| {
                    views.event(&json!({
                    "ticket": data["ticket"], "action":operation, "key":key, "value":value,
                }).to_string()).unwrap()
                };
            let event = match question {
                Dialog::Alert(alert) => {
                    assert_eq!(modal["kind"], "alert");
                    answer("press", alert.buttons[0].key.as_str(), &Value::Null)
                }
                Dialog::Sheet(sheet) => {
                    assert_eq!(modal["kind"], "sheet");
                    let button = sheet.buttons.iter().find(|button| button.enabled).unwrap();
                    answer("press", button.key.as_str(), &Value::Null)
                }
                Dialog::File(file) => {
                    assert_eq!(modal["kind"], "file");
                    if matches!(file.purpose, FileUse::Save { .. }) {
                        assert_eq!(modal["filters"], json!(["Viareto Rules (*.viareto-rules)"]));
                    }
                    answer("file", file.key.as_str(), &json!("/tmp/a #1.viareto-rules"))
                }
            };
            assert_eq!(screen.check(&event), Ok(()));
            let behind = if surface == Surface::Settings {
                answer("toggle", "start-at-login", &json!(true))
            } else {
                answer("type", "name", &json!("underneath"))
            };
            assert!(matches!(
                screen.check(&behind),
                Err(viareto_ui_model::Refused::Covered(_))
            ));
        }
    }

    #[test]
    fn incomplete_edits_do_not_become_a_change() {
        assert_eq!(
            change("time", &json!(1439)),
            Some(Change::Timed(Time {
                hour: 23,
                minute: 59
            }))
        );
        for (op, value) in [
            ("time", json!(1440)),
            ("time", json!(-1)),
            ("time", json!(1.5)),
            ("remove", json!(["rule/wiki", false])),
            ("move", json!({"item":false})),
            ("move", json!({"item":"a","before":false})),
            ("record", json!({"scan":0})),
            ("file", json!("")),
            ("file", json!("../relative")),
            ("file", json!("//example.test/path")),
            ("file", json!("/a\0b")),
            ("file", json!("https://example.test/")),
            ("type", json!(null)),
        ] {
            assert_eq!(change(op, &value), None, "{op} {value:?}");
        }
    }

    #[test]
    fn only_a_request_for_the_window_comes_forward() {
        let mut views = Views::default();
        let mut screen = sample(Surface::Settings);
        let first = views.draw(screen.frame()).unwrap();
        assert_eq!(first["present"], true);
        let Content::Form(mut form) = screen.frame().content.clone() else {
            unreachable!()
        };
        form.title.push('!');
        let next = screen.update(Content::Form(form), None).unwrap();
        assert_eq!(views.draw(next).unwrap()["present"], false);
        assert_eq!(views.draw(next).unwrap()["present"], true);
    }

    #[test]
    fn the_normal_size_belongs_to_one_window_and_a_current_ticket() {
        let mut views = Views::default();
        let extent = Extent {
            width: 860,
            height: 506,
        };
        for surface in Surface::ALL {
            let frame = sample(surface);
            let before = views.draw(frame.frame()).unwrap();
            let ticket = before["ticket"].as_str().unwrap();
            assert!(before.get("extent").is_none());
            assert!(views.resized(ticket, -1, 200).is_none());
            let expected = if matches!(surface, Surface::Picker | Surface::TrayMenu) {
                None
            } else {
                Some(Signal::Sized(surface, extent))
            };
            assert_eq!(views.resized(ticket, 860, 506), expected);
            assert!(views.resized(ticket, 860, 506).is_none());
            assert!(views.draw(frame.frame()).unwrap().get("extent").is_none());
            assert!(views.resized(ticket, 860, 800).is_none());
            views.hide(surface);
            let restored = views.draw(frame.frame()).unwrap();
            assert_eq!(restored.get("extent").is_some(), expected.is_some());
        }
        views.sizes(&[(Surface::Settings, extent)]);
        for surface in [Surface::Settings, Surface::History] {
            views.hide(surface);
            let restored = views.draw(sample(surface).frame()).unwrap();
            assert_eq!(
                restored.get("extent").is_some(),
                surface == Surface::Settings
            );
        }
    }

    #[test]
    fn only_the_current_view_can_send_an_event() {
        let mut views = Views::default();
        let mut screen = sample(Surface::Settings);
        let first = views.draw(screen.frame()).unwrap();
        let mut answer = json!({
            "ticket": first["ticket"], "action": "toggle", "key": "start-at-login", "value": false,
        });
        let event = views.event(&answer.to_string()).unwrap();
        assert_eq!(screen.check(&event), Ok(()));
        assert_eq!(
            event.action,
            Action::Used("start-at-login".into(), Change::Switched(false))
        );
        let welcome = sample(Surface::Welcome);
        let other = views.draw(welcome.frame()).unwrap();
        assert_eq!(views.event(&answer.to_string()), Some(event));
        let Content::Form(mut form) = screen.frame().content.clone() else {
            unreachable!()
        };
        form.title.push('!');
        let next = screen.update(Content::Form(form), None).unwrap();
        let second = views.draw(next).unwrap();
        assert!(views.event(&answer.to_string()).is_none());
        answer["ticket"] = second["ticket"].clone();
        assert_eq!(
            views.event(&answer.to_string()).unwrap().serial,
            next.serial
        );
        views.hide(Surface::Settings);
        assert!(views.event(&answer.to_string()).is_none());
        let reply = json!({"ticket": other["ticket"], "action": "press", "key": "done"});
        let done = views.event(&reply.to_string()).unwrap();
        assert_eq!(welcome.check(&done), Ok(()));
    }

    #[test]
    fn the_menu_and_its_submenus_belong_to_their_screen() {
        let mut views = Views::default();
        let screen = sample(Surface::TrayMenu);
        let view = views.draw(screen.frame()).unwrap();
        let entries = view["entries"].as_array().unwrap();
        let checked = entries
            .iter()
            .find(|e| e["key"] == "primary/firefox")
            .unwrap();
        assert_eq!(checked["checked"], true);
        assert_eq!(checked["alternate"], "Start Firefox");
        assert_eq!(checked["sequence"], "Meta+1");
        assert!(entries.iter().any(|e| e["kind"] == "separator"));
        assert!(entries.iter().any(|e| e["kind"] == "heading"));
        assert!(entries.iter().any(|e| e["badge"]["label"] == "W"));
        let work = entries.iter().find(|e| e["label"] == "Mode: Work").unwrap();
        assert_eq!(work["items"][1]["checked"], true);
        let response =
            json!({"ticket":view["ticket"],"action":"press","key":work["items"][1]["key"]})
                .to_string();
        let event = views.event(&response).unwrap();
        assert_eq!(screen.check(&event), Ok(()));
        assert_eq!(
            event.action,
            Action::Used("mode/work".into(), Change::Pressed(Vec::new()))
        );
        views.draw(screen.frame()).unwrap();
        assert!(views.event(&response).is_none());
        views.hide(Surface::TrayMenu);
        assert!(views.event(&response).is_none());
    }

    #[test]
    fn an_unavailable_view_invalidates_its_previous_controls() {
        let mut views = Views::default();
        let screen = sample(Surface::Settings);
        let old = views.draw(screen.frame()).unwrap();
        let mut next = screen.frame().clone();
        next.content = samples::content(Surface::TrayMenu);
        assert!(views.draw(&next).is_none());
        let reply = json!({"ticket": old["ticket"], "action": "close"});
        assert!(views.event(&reply.to_string()).is_none());
    }

    #[test]
    fn text_stays_data_and_a_bad_or_disabled_action_has_no_effect() {
        let mut screen = sample(Surface::Settings);
        let mut views = Views::default();
        let Content::Form(mut form) = screen.frame().content.clone() else {
            unreachable!()
        };
        let text = "<img src='http://example.test/'> — \"\nالروابط";
        form.title = text.into();
        let field = &mut form.pages[0].sections[1].rows[0];
        field.enabled = false;
        let key = field.key.clone();
        let data = views
            .draw(screen.update(Content::Form(form), None).unwrap())
            .unwrap();
        assert_eq!(data["title"], text);
        assert_eq!(data["sections"][1]["rows"][0]["enabled"], false);
        let mut answer = json!({
            "ticket": data["ticket"], "action": "choose", "key": key.as_str(), "value": "ru",
        });
        let event = views.event(&answer.to_string()).unwrap();
        assert!(screen.check(&event).is_err());
        answer["value"] = json!(true);
        assert!(views.event(&answer.to_string()).is_none());
        assert!(views.event("not JSON").is_none());
    }
}
