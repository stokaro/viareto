//! The cursor moves locally while the application owns the link, the
//! choices and their keys. No position from QML can name a different link.

use serde_json::{Value, json};
use viareto_ui_model::{
    Check, Icon, Key, KeyName, Layout, Modifier, Picker, Shortcut, Size, Spot, Step, linux_keys,
};

use crate::keys;
use crate::views::{badge, buttons, icon, menu, tone};

pub(crate) struct Panel {
    description: Picker,
    focus: Spot,
    home: usize,
    place: crate::place::Place,
}

fn check(check: &Check) -> Value {
    json!({"key":check.key.as_str(), "label":check.label, "on":check.on})
}

impl Panel {
    pub(crate) fn draw(picker: &Picker, old: Option<&Self>) -> (Self, Value) {
        let home = picker.start();
        let initial = if picker.edit.is_some() {
            Spot::Link
        } else {
            Spot::Entry(home)
        };
        let (focus, home) = old.map_or((initial, home), |old| {
            picker.after(&old.description, Some(old.focus), old.home)
        });
        let panel = Self {
            description: picker.clone(),
            place: old.map_or_else(Default::default, |old| old.place),
            focus,
            home,
        };
        let entries: Vec<_> = picker.entries.iter().map(|e| {
            json!({
                "key":e.key.as_str(), "name":e.name, "detail":e.detail, "label":e.label,
                "tooltip":picker.tooltip(e), "icon":icon(Some(&e.icon)),
                "badge":badge(e.badge.as_ref()), "keys":e.keys().join("  "), "menu":menu(&e.menu),
            })
        }).collect();
        let filter = picker.filter.as_ref().map(|f| json!({
            "key":f.key.as_str(), "label":f.label, "text":f.text, "stays":f.stays, "found":f.found,
        }));
        let edit = picker.edit.as_ref().map(|e| {
            json!({
                "key":e.key.as_str(), "label":e.label, "text":e.text, "cancel":e.cancel.as_str(),
            })
        });
        let always = picker.always.as_ref().map(|a| {
            json!({
                "check":check(&a.check), "detail":a.detail,
            })
        });
        let waiting = picker.waiting.as_ref().map(|w| {
            let links: Vec<_> = w
                .links
                .iter()
                .map(|l| {
                    json!({
                        "check":check(&l.check), "detail":l.detail,
                    })
                })
                .collect();
            json!({"all":check(&w.all), "links":links, "buttons":buttons(&w.buttons)})
        });
        let sign = picker.sign.as_ref().map(|s| {
            json!({
                "text":s.text, "icon":icon(Some(&Icon::Symbol(s.symbol))),
            })
        });
        // Linux has no outgoing system share panel. The application omits
        // this action there, but the platform-independent sample has one.
        let actions = |before| {
            let list: Vec<_> = picker
                .actions
                .iter()
                .filter(|a| a.before == before && a.share.is_none())
                .map(|a| a.button.clone())
                .collect();
            buttons(&list)
        };
        let code = picker.code.as_ref().map(|code| {
            let (side, points) = code.points(1);
            let pixels: String = points
                .into_iter()
                .map(|b| if b { '1' } else { '0' })
                .collect();
            json!({"text":code.text,"beside":code.beside.as_str(),"turn":code.turn,
                "side":side,"square":code.square(232),"dots":pixels})
        });
        let (style, line) = picker.line(&[], false);
        let hints: Vec<_> = picker
            .held
            .iter()
            .map(|hint| {
                let key = match hint.modifier {
                    Modifier::Control => "ctrl",
                    Modifier::Alt => "alt",
                    Modifier::Command => "meta",
                    Modifier::Shift => "shift",
                    Modifier::Fn => "fn",
                };
                json!({"key":key, "label":hint.label})
            })
            .collect();
        let size = match picker.icon_size {
            Size::Small => 0,
            Size::Medium => 1,
            Size::Large => 2,
        };
        let fields = json!({
            "kind":"picker", "title":picker.label, "list":picker.layout==Layout::List,
            "entries":entries, "size":size,"names":picker.show_names, "room":picker.room(),
            "mark":panel.position(), "filter":filter,"edit":edit,"always":always,"waiting":waiting,
            "quiet":picker.quiet,"blocked":picker.is_blocked(),"held":hints,"line":line,"tone":tone(style),
            "link":picker.link,"short":picker.link_text(),"ownLine":picker.has_link_line(),
            "sign":sign, "before":actions(true), "after":actions(false), "code":code,
        });
        (panel, fields)
    }

    fn position(&self) -> Value {
        let picker = &self.description;
        json!({
            "key":picker.key_at(self.focus).map(Key::as_str),
            "home":picker.key_at(Spot::Entry(self.home)).map(Key::as_str),
            "canChoose":picker.is_for_return(self.focus),
        })
    }

    fn go(&mut self, to: Spot) -> Value {
        if let Spot::Entry(at) = to {
            self.home = at;
        }
        self.focus = to;
        json!({"do":"focus","mark":self.position()})
    }

    pub(crate) fn input(&mut self, input: &Value) -> Value {
        let picker = &self.description;
        let kind = input["kind"].as_str().unwrap_or_default();
        if kind == "place" {
            return self.place.update(input);
        }
        let step = match kind {
            "next" => Some(Step::Next),
            "previous" => Some(Step::Previous),
            "left" => Some(Step::Left),
            "right" => Some(Step::Right),
            "up" => Some(Step::Up),
            "down" => Some(Step::Down),
            _ => None,
        };
        let held = keys::held(&input["held"]);
        if let Some(step) = step {
            if matches!(step, Step::Left | Step::Right)
                && (self.focus == Spot::Link
                    || self.focus == Spot::Filter
                        && (picker.layout == Layout::List || !held.is_empty()))
            {
                return json!({"do":"native"});
            }
            let columns = input["columns"].as_u64().unwrap_or(1).clamp(1, 1024) as usize;
            return self.go(picker.step(self.focus, step, columns, self.home));
        }
        if matches!(kind, "hover" | "focus") {
            let key = input["key"].as_str().unwrap_or_default();
            if let Some(spot) = picker.find(&Key::from(key)) {
                if kind == "hover"
                    && let Spot::Entry(at) = spot
                {
                    self.home = at;
                    if matches!(self.focus, Spot::Entry(_)) {
                        self.focus = spot;
                    }
                    return json!({"do":"mark","mark":self.position()});
                }
                return self.go(spot);
            }
            return Value::Null;
        }
        if kind == "home" {
            return self.go(Spot::Entry(self.home));
        }
        if kind == "find" && picker.filter.is_some() {
            return self.go(Spot::Filter);
        }
        self.shortcut(input, &held)
    }

    // Compare the character with the one produced in the current layout.
    // Ctrl may replace the text with a control character. Qt still gives
    // us the printable key and the physical position.
    fn shortcut(&self, input: &Value, held: &[Modifier]) -> Value {
        let picker = &self.description;
        let typed = input["typed"].as_str().unwrap_or_default();
        let text = input["text"].as_str().unwrap_or_default();
        let key = input["key"].as_str().unwrap_or_default();
        let place = input["scan"]
            .as_u64()
            .and_then(|code| linux_keys::place(u32::try_from(code).ok()?));
        let letters = [
            text.chars().next(),
            key.chars().next().filter(|_| key.chars().count() == 1),
        ];
        let matches = |c: char| {
            letters
                .iter()
                .flatten()
                .any(|letter| letter.to_lowercase().eq(c.to_lowercase()))
        };
        let same = |shortcut: &Shortcut| {
            let name = match shortcut.key {
                KeyName::Character(c) => matches(c),
                KeyName::Delete => key == "Delete",
                KeyName::Backspace => key == "Backspace",
                KeyName::Place(name) => Some(name) == place,
                _ => false,
            };
            name && held.len() == shortcut.modifiers.len()
                && held.iter().all(|m| shortcut.modifiers.contains(m))
        };
        let native = json!({"do":"native"});
        let ctrl = |key| {
            same(&Shortcut::new(
                &[Modifier::Control],
                KeyName::Character(key),
            ))
        };
        let is_link = self.focus == Spot::Link;
        if is_link && ctrl('c') {
            return native;
        }
        let press = |button: &viareto_ui_model::Button| {
            if button.enabled {
                json!({"do":"press","key":button.key.as_str()})
            } else {
                json!({"do":"skip"})
            }
        };
        for action in &picker.actions {
            if action.share.is_none() && action.button.shortcut.as_ref().is_some_and(same) {
                return press(&action.button);
            }
        }
        if picker.filter.is_some() && ctrl('f') {
            return json!({"do":"find"});
        }
        if is_link {
            return native;
        }
        if let Some(waiting) = &picker.waiting
            && self.focus != Spot::Filter
        {
            if let Some(button) = waiting
                .buttons
                .iter()
                .find(|b| b.shortcut.as_ref().is_some_and(same))
            {
                return press(button);
            }
            if ctrl('a') {
                return json!({"do":"all","key":waiting.all.key.as_str()});
            }
        }
        let filtering = picker.is_filtering(self.focus, typed);
        let letter = picker
            .entries
            .iter()
            .find(|entry| !filtering && entry.letter.is_some_and(matches));
        let digit = || {
            picker
                .entries
                .iter()
                .find(|entry| entry.digit.is_some_and(matches))
        };
        let physical = || {
            // Some digit positions produce letters on a Czech keyboard.
            if filtering && letters.iter().flatten().any(|c| c.is_alphabetic()) {
                return None;
            }
            let key = place?.strip_prefix("Digit")?.chars().next()?;
            picker.entries.iter().find(|entry| entry.digit == Some(key))
        };
        if let Some(entry) = letter.or_else(digit).or_else(physical) {
            let digit = text.chars().next().is_some_and(|c| c.is_ascii_digit());
            return json!({"do":"choose","key":entry.key.as_str(),
                "omitShift":self.focus==Spot::Filter && digit});
        }
        native
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::Views;
    use viareto_ui_model::{Content, Screen, Surface, samples};

    #[test]
    fn focus_belongs_to_the_frame_and_tracks_the_key_across_an_update() {
        let mut views = Views::default();
        let mut screen = Screen::new(Surface::Picker, Content::Picker(samples::list())).unwrap();
        let first = views.draw(screen.frame()).unwrap();
        let ticket = first["ticket"].as_str().unwrap();
        let down = r#"{"kind":"down","columns":1}"#;
        let next = views.navigate(ticket, down).unwrap();
        assert_eq!(next["mark"]["home"], "chrome:work");
        let mut more = samples::list();
        more.entries.swap(1, 2);
        let frame = screen.update(Content::Picker(more), None).unwrap();
        let new = views.draw(frame).unwrap();
        assert_eq!(new["mark"]["home"], "chrome:work");
        assert!(views.navigate(ticket, down).is_none());
        let next = screen
            .update(Content::Picker(samples::filtered()), None)
            .unwrap();
        let found = views.draw(next).unwrap();
        assert_eq!(found["mark"]["home"], found["entries"][0]["key"]);
        assert_eq!(found["room"], 18);
        let frame = screen
            .update(Content::Picker(samples::editing(Some("Cannot open"))), None)
            .unwrap();
        let editing = views.draw(frame).unwrap();
        assert_eq!(editing["mark"]["key"], editing["edit"]["key"]);
        assert_eq!(editing["mark"]["canChoose"], false);
        assert_eq!(editing["line"], "Cannot open");
        views.hide(Surface::Picker);
        assert!(
            views
                .navigate(editing["ticket"].as_str().unwrap(), down)
                .is_none()
        );
    }

    #[test]
    fn a_digit_position_that_types_a_letter_can_start_a_search_in_the_field() {
        let (mut panel, _) = Panel::draw(&samples::list(), None);
        let key = json!({"kind":"shortcut","scan":11,"text":"ě","key":"Ě","typed":""});
        assert_eq!(panel.input(&key)["key"], "chrome:work");
        assert_eq!(panel.input(&json!({"key":"F"}))["key"], "firefox");
        panel.input(&json!({"kind":"find"}));
        assert_eq!(panel.input(&key)["do"], "native");
        assert_eq!(panel.input(&json!({"key":"F"}))["do"], "native");
        let digit = panel.input(&json!({"text":"2","held":{"shift":true}}));
        assert_eq!(digit["key"], "chrome:work");
        assert_eq!(digit["omitShift"], true);
        let (mut edit, _) = Panel::draw(&samples::editing(None), Some(&panel));
        assert_eq!(edit.input(&json!({"text":"2"}))["do"], "native");
        assert_eq!(
            edit.input(&json!({"key":"C","held":{"ctrl":true}}))["do"],
            "native"
        );
        assert_eq!(edit.input(&json!({"kind":"left"}))["do"], "native");
    }

    #[test]
    fn the_code_keeps_its_white_border_and_has_no_share_action_on_linux() {
        let (_, data) = Panel::draw(&samples::with_code(8), None);
        let code = &data["code"];
        assert_eq!(code["side"], 33);
        assert_eq!(code["turn"], 8);
        let dots = code["dots"].as_str().unwrap().as_bytes();
        assert_eq!(dots.len(), 33 * 33);
        for (index, dot) in dots.iter().enumerate() {
            if !(4..29).contains(&(index % 33)) || !(4..29).contains(&(index / 33)) {
                assert_eq!(*dot, b'0');
            }
        }
        assert_eq!(dots[4 * 33 + 4], b'1');
        assert_eq!(data["after"].as_array().unwrap().len(), 1);
        assert_eq!(data["after"][0]["key"], "copy");
    }
}
