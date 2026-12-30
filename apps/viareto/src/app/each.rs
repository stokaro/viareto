//! The window where each waiting link gets a destination of its own.

use viareto_core::ports::Calendar;
use viareto_core::say;
use viareto_core::target::Target;
use viareto_core::waiting::{List, Waiting};
use viareto_ui_model::{
    Button, ButtonRole, Change, Choice as Offered, Content, Control, Form, Icon, Key, Page, Row,
    Section, Symbol,
};

use super::{picker, place};

const PAGE: &str = "waiting";
/// The choice for all links.
const ALL: &str = "all";
const LINK: &str = "link";
const OPEN: &str = "open";
const CANCEL: &str = "cancel";
// The destinations that are no browser.
const LATER: &str = "later";
const DISCARD: &str = "discard";
/// What the choice for all links shows when they do not have the same one.
const MIXED: &str = "mixed";
/// The most letters of a link that a line shows.
const MOST: usize = 72;

/// What the window wants the application to do.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Nothing,
    /// Send every link to its destination.
    Send,
    Close,
}

/// The window: the destination of each link that has one.
#[derive(Debug, Default)]
pub struct Each {
    chosen: Vec<(u64, Key)>,
}

fn link_key(link: &Waiting) -> Key {
    Key::from(LINK).part(&link.id.to_string())
}

impl Each {
    fn chosen(&self, link: &Waiting) -> Key {
        let mut chosen = self.chosen.iter();
        chosen
            .find(|(id, _)| *id == link.id)
            .map_or_else(|| LATER.into(), |(_, key)| key.clone())
    }

    fn choose(&mut self, link: &Waiting, key: &Key) {
        self.chosen.retain(|(id, _)| *id != link.id);
        self.chosen.push((link.id, key.clone()));
    }

    pub fn keep_available(&mut self, list: &List) {
        let options = list.choices();
        self.chosen
            .retain(|(_, key)| !opens(key) || place::chosen(&options, key).is_some());
    }

    pub fn describe(&self, list: &List, calendar: &dyn Calendar) -> Content {
        let mut options = vec![Offered::new(LATER, say!("each-later"))];
        options.extend(list.choices().iter().map(|choice| {
            let mut option = Offered::new(Key::new(place::key(&choice.place)), &choice.name)
                .icon(place::icon(&choice.place));
            option.badge = place::badge(&choice.place);
            option
        }));
        options.push(Offered::new(DISCARD, say!("discard")).icon(Icon::Symbol(Symbol::Remove)));

        let row = |link: &Waiting| {
            let control = Control::Choice {
                options: options.clone(),
                chosen: Some(self.chosen(link)),
            };
            let label = place::short_link(link.decision.wanted().as_str(), MOST);
            Row::new(link_key(link), label, control)
                .verbatim()
                .help(picker::origin(link, calendar))
        };
        let mut chosen: Vec<Key> = list.asked().map(|link| self.chosen(link)).collect();
        let opened = chosen.iter().filter(|key| opens(key)).count();
        let discarded = chosen.iter().filter(|key| key.as_str() == DISCARD).count();
        chosen.dedup();
        let mut for_all = options.clone();
        let chosen = match &chosen[..] {
            [one] => one.clone(),
            _ => {
                let mixed = Offered::new(MIXED, say!("each-mixed")).enabled(false);
                for_all.insert(0, mixed);
                MIXED.into()
            }
        };
        let all = Control::Choice {
            options: for_all,
            chosen: Some(chosen),
        };
        let send = match (opened, discarded) {
            (0, 0) => say!("open"),
            (0, _) => say!("discard-links", count = discarded),
            (_, 0) => say!("open-links", count = opened),
            (_, _) => say!("open-and-discard", opened = opened, discarded = discarded),
        };
        let page = Page::new(
            PAGE,
            say!("each-title"),
            vec![
                Section::new(vec![
                    Row::new(ALL, say!("each-all"), all).help(say!("each-all-help")),
                ]),
                Section::new(list.asked().map(row).collect()),
            ],
        );
        Content::Form(Form {
            title: say!("each-title"),
            page: page.key.clone(),
            pages: vec![page],
            search: None,
            buttons: vec![
                Button::new(CANCEL, say!("cancel")).role(ButtonRole::Cancel),
                Button::new(OPEN, send)
                    .role(ButtonRole::Default)
                    .enabled(opened + discarded > 0),
            ],
            reveal: None,
        })
    }

    pub fn used(&mut self, key: &Key, change: &Change, list: &List) -> Wish {
        match (key.as_str(), change) {
            (OPEN, _) => return Wish::Send,
            (CANCEL, _) => return Wish::Close,
            (ALL, Change::Chosen(chosen)) => {
                for link in list.asked() {
                    self.choose(link, chosen);
                }
            }
            (_, Change::Chosen(chosen)) => {
                if let Some(link) = list.asked().find(|link| link_key(link) == *key) {
                    self.choose(link, chosen);
                }
            }
            _ => {}
        }
        Wish::Nothing
    }

    /// The links for each destination, in the order of the list. Those without
    /// a target are given up, and those that wait are not in it.
    pub fn sent(&self, list: &List) -> Vec<(Vec<u64>, Option<Target>)> {
        let mut sent: Vec<(Key, Vec<u64>, Option<Target>)> = Vec::new();
        for link in list.asked() {
            let key = self.chosen(link);
            if let Some((_, links, _)) = sent.iter_mut().find(|(other, ..)| *other == key) {
                links.push(link.id);
                continue;
            }
            let target = place::chosen(&list.choices(), &key);
            // A browser that has gone since keeps its links waiting.
            if target.is_some() || key.as_str() == DISCARD {
                sent.push((key, vec![link.id], target));
            }
        }
        sent.into_iter()
            .map(|(_, links, target)| (links, target))
            .collect()
    }
}

/// Whether this is a browser.
fn opens(key: &Key) -> bool {
    !matches!(key.as_str(), LATER | DISCARD)
}
