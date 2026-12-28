//! A window sees only the page it is drawing and an opaque number. The
//! application owns the settings and checks each event against its screen.

use std::collections::HashMap;

use serde_json::{Value, json};
use viareto_ui_model::{
    Action, Button, ButtonLook, ButtonRole, Change, Choice, Content, Control, Event, Form, Frame,
    Icon, Key, Row, Serial, Surface, Symbol, Tone,
};

#[derive(Default)]
pub(crate) struct Views {
    // Decimal strings cross the QML boundary without rounding to a JS number.
    next: u64,
    shown: HashMap<Surface, (String, Serial)>,
}

impl Views {
    pub(crate) fn draw(&mut self, frame: &Frame) -> Option<Value> {
        // Once the application sends another frame, no control in the former
        // one may act on it, even if a component is unavailable.
        self.hide(frame.surface);
        let Content::Form(form) = &frame.content else {
            return None;
        };
        if frame.dialog.is_some() {
            return None;
        }
        let mut data = page(form)?;
        self.next += 1;
        let ticket = self.next.to_string();
        data["ticket"] = json!(ticket);
        data["surface"] = json!(frame.surface.name());
        data["rtl"] = json!(frame.is_rtl);
        self.shown.insert(frame.surface, (ticket, frame.serial));
        Some(data)
    }

    pub(crate) fn hide(&mut self, surface: Surface) {
        self.shown.remove(&surface);
    }

    /// Reject events from a view that has since been replaced. In particular,
    /// never stamp an old click with the new page's serial.
    pub(crate) fn event(&self, answer: &str) -> Option<Event> {
        let data: Value = serde_json::from_str(answer).ok()?;
        let ticket = data["ticket"].as_str()?;
        let (&surface, (_, serial)) = self.shown.iter().find(|(_, (n, _))| n == ticket)?;
        let action = match data["action"].as_str()? {
            "close" => Action::Dismissed,
            operation => {
                let key = Key::from(data["key"].as_str()?);
                let change = match operation {
                    "press" => Change::Pressed(Vec::new()),
                    "toggle" => Change::Switched(data["value"].as_bool()?),
                    "choose" => Change::Chosen(Key::from(data["value"].as_str()?)),
                    _ => return None,
                };
                Action::Used(key, change)
            }
        };
        Some(Event {
            surface,
            serial: *serial,
            action,
        })
    }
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
    let mut groups = Vec::new();
    for section in &current.sections {
        let fields = section.rows.iter().map(row).collect::<Option<Vec<_>>>()?;
        groups.push(json!({"title": section.title, "note": section.note, "rows": fields}));
    }
    Some(json!({
        "title": form.title,
        "pages": tabs, "page": current.key.as_str(), "heading": current.label,
        "sections": groups, "buttons": buttons(&form.buttons),
    }))
}

fn row(row: &Row) -> Option<Value> {
    let field = match &row.control {
        Control::Switch(on) => json!({"kind": "toggle", "on": on}),
        Control::Choice { options, chosen } => {
            let values: Vec<_> = options.iter().map(option).collect();
            let index = options
                .iter()
                .position(|choice| chosen.as_ref() == Some(&choice.key));
            json!({"kind": "choice", "options": values, "index": index})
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
            "kind": "value", "text": text, "tone": tone(*kind), "code": code,
        }),
        Control::Buttons(actions) => json!({"kind": "buttons", "buttons": buttons(actions)}),
        Control::Text(_) | Control::Time(_) | Control::Shortcut(_) | Control::Items(_) => {
            return None;
        }
    };
    Some(json!({
        "key": row.key.as_str(), "label": row.label, "help": row.help, "problem": row.problem,
        "enabled": row.enabled, "managed": row.is_managed, "field": field,
    }))
}

fn option(choice: &Choice) -> Value {
    json!({
        "key": choice.key.as_str(), "label": choice.label,
        "enabled": choice.enabled, "icon": icon(choice.icon.as_ref()),
        "group": choice.group,
    })
}

fn tone(tone: Tone) -> &'static str {
    match tone {
        Tone::Plain => "",
        Tone::Secondary => "secondary",
        Tone::Success => "dialog-positive",
        Tone::Info => "dialog-information",
        Tone::Warning => "dialog-warning",
        Tone::Error => "dialog-error",
    }
}

fn buttons(buttons: &[Button]) -> Vec<Value> {
    buttons
        .iter()
        .map(|b| {
            json!({
                "key": b.key.as_str(), "label": b.label, "enabled": b.enabled,
                "icon": icon(b.icon.as_ref()), "link": b.look == ButtonLook::Link,
                "primary": b.role == ButtonRole::Default,
            })
        })
        .collect()
}

fn icon(icon: Option<&Icon>) -> &'static str {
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
            _ => "",
        },
        _ => "",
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
    fn an_unavailable_view_invalidates_its_previous_controls() {
        let mut views = Views::default();
        let screen = sample(Surface::Settings);
        let old = views.draw(screen.frame()).unwrap();
        let mut next = screen.frame().clone();
        next.dialog = Some(samples::dialogs().remove(0).1);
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
