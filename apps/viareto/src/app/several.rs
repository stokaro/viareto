//! A destination that names several browsers, in the settings and in the
//! editor for rules: the running browser, the one used last, and a short list
//! for the picker.
//!
//! The rows below the choice are the browsers in the order of the user, and
//! where a link goes when none of them applies.

use viareto_core::choice::Choice as Listed;
use viareto_core::target::{Several, Target, Way};
use viareto_ui_model::{
    Button, Change, Choice, Control, Icon, Item, Items, Key, Reorder, Row, Symbol,
};

use super::place;
use crate::work::Seen;

/// The parts of the key of a row, after the one of the destination.
const AMONG: &str = "among";
const PLACE: &str = "place";
const ADD: &str = "add";
const OTHERWISE: &str = "otherwise";
/// The choice for the case that the user has named nothing.
const DEFAULT: &str = "default";

const fn way_key(way: Way) -> &'static str {
    match way {
        Way::Running => "running",
        Way::LastUsed => "last-used",
        Way::Shortlist => "shortlist",
    }
}

pub const fn name(way: Way) -> &'static str {
    match way {
        Way::Running => "The running browser",
        Way::LastUsed => "The browser used last",
        Way::Shortlist => "Ask with a short list",
    }
}

pub const fn icon(way: Way) -> Icon {
    Icon::Symbol(match way {
        Way::Running => Symbol::Browser,
        Way::LastUsed => Symbol::History,
        Way::Shortlist => Symbol::Ask,
    })
}

/// The destination that the rows are about, and what depends on where it is
/// in the settings.
#[derive(Clone, Copy)]
pub struct Field<'a> {
    /// The key of the choice above the rows.
    pub key: &'static str,
    pub target: &'a Target,
    /// It is the primary browser, so no primary browser can stand in.
    pub is_primary: bool,
}

/// The choices for a destination that can also name several browsers.
pub fn choices(
    list: &[Listed],
    target: Option<&Target>,
    seen: &Seen,
) -> (Vec<Choice>, Option<Key>) {
    let way = target.and_then(Target::several).map(|(way, _)| way);
    let single = target.filter(|_| way.is_none());
    let (mut options, chosen) = place::choices(list, single, seen);
    for one in Way::ALL {
        // Nobody can choose what the desktop does not tell.
        if one != Way::LastUsed || way == Some(one) || seen.fronts_unseen.is_none() {
            options.push(Choice::new(way_key(one), name(one)).icon(icon(one)));
        }
    }
    (options, way.map(|way| way_key(way).into()).or(chosen))
}

/// The destination behind a choice. `None` for the one that is set already.
pub fn chosen(
    list: &[Listed],
    key: &Key,
    old: Option<&Target>,
    is_primary: bool,
) -> Option<Target> {
    let mut ways = Way::ALL.into_iter();
    let Some(way) = ways.find(|way| way_key(*way) == key.as_str()) else {
        return place::chosen(list, key);
    };
    let before = old.and_then(Target::several);
    if before.is_some_and(|(before, _)| before == way) {
        return None;
    }
    let shown: Vec<Listed> = list.iter().filter(|choice| choice.shown).cloned().collect();
    Some(way.after(old, is_primary, &shown))
}

fn among_key(name: &str) -> Key {
    Key::from(name).part(AMONG)
}

fn item_key(name: &str, index: usize) -> Key {
    among_key(name).part(&index.to_string())
}

/// The places that the list does not have yet, beside the entry with this
/// number.
fn free(list: &[Listed], several: &Several, beside: Option<usize>) -> Vec<Listed> {
    let others = several.among.iter().enumerate();
    let others: Vec<&Target> = others
        .filter(|(index, _)| Some(*index) != beside)
        .map(|(_, target)| target)
        .collect();
    let is_free = |choice: &&Listed| {
        let place = choice.place.target();
        !others.iter().any(|other| other.is_same(&place))
    };
    list.iter().filter(is_free).cloned().collect()
}

/// The rows below the choice. A single destination has none.
pub fn rows(field: Field<'_>, list: &[Listed], selected: Vec<Key>, seen: &Seen) -> Vec<Row> {
    let Some((way, several)) = field.target.several() else {
        return Vec::new();
    };
    let item = |(index, target): (usize, &Target)| {
        let (key, name) = (item_key(field.key, index), format!("Browser {}", index + 1));
        let (options, chosen) = place::places(&free(list, several, Some(index)), target, seen);
        let chosen = Some(chosen);
        let choice = Control::Choice { options, chosen };
        let mut row = Row::new(key.part(PLACE), name.clone(), choice);
        // A profile that is gone does not count either, because there are
        // other browsers to choose from.
        let problem = place::stored(target, seen).problem;
        row.problem = problem.map(|_| "It is not on this computer, so it is left out.".to_owned());
        let mut item = Item::new(key, name);
        item.rows = vec![row];
        item
    };
    let items = Items {
        items: several.among.iter().enumerate().map(item).collect(),
        selected,
        empty: match way {
            Way::Shortlist => "Add the browsers that the picker shows.",
            _ => "Every shown browser counts. Add one to name them yourself.",
        }
        .to_owned(),
        remove: Some("Remove".to_owned()),
        reorder: Some(Reorder {
            up: "Move Up".to_owned(),
            down: "Move Down".to_owned(),
        }),
        buttons: vec![
            Button::new(Key::from(field.key).part(ADD), "Add Browser")
                .icon(Icon::Symbol(Symbol::Add))
                .enabled(!free(list, several, None).is_empty()),
        ],
    };
    let help = match way {
        Way::Running => "The first one that has a window gets the link.",
        Way::LastUsed => "The one that you used last gets the link.",
        Way::Shortlist => {
            "The picker shows only these. When one of them alone is on this computer, it opens \
             the link at once."
        }
    };
    let mut among = Row::new(among_key(field.key), "Browsers", Control::Items(items));
    among = among.help(help).words(&["order", "profile"]);
    if way == Way::Shortlist && several.among.is_empty() {
        among = among.problem("A short list needs a browser.");
    }
    vec![among, otherwise(field, way, several, list, seen)]
}

/// Where a link goes when none of the browsers applies.
fn otherwise(field: Field<'_>, way: Way, several: &Several, list: &[Listed], seen: &Seen) -> Row {
    let target = several.otherwise.as_deref();
    let (mut options, chosen) = place::choices(list, target, seen);
    let default = match field.is_primary {
        true => "The first shown browser",
        false => "The primary browser",
    };
    options.insert(0, Choice::new(DEFAULT, default));
    let mut row = Row::new(
        Key::from(field.key).part(OTHERWISE),
        "Otherwise",
        Control::Choice {
            options,
            chosen: chosen.or_else(|| Some(DEFAULT.into())),
        },
    );
    row.problem = target.and_then(|target| place::stored(target, seen).problem);
    row.help(match way {
        Way::Running => "Opens the link when none of them has a window.",
        Way::LastUsed => "Opens the link when you have used none of them since Viareto started.",
        Way::Shortlist => "Opens the link when none of them is on this computer.",
    })
    .words(&["fallback", "else"])
}

/// What the user did in one of the rows.
#[derive(Debug, PartialEq)]
pub enum Used {
    Selected(Vec<Key>),
    /// The new destination, and what is selected after that.
    Changed(Target, Vec<Key>),
}

/// `None` when the row belongs to something else, or when nothing changes.
pub fn used(field: Field<'_>, list: &[Listed], key: &Key, change: &Change) -> Option<Used> {
    let mut target = field.target.clone();
    let several = target.several_mut()?;
    let count = several.among.len();
    let index = |key: &Key| (0..count).find(|index| item_key(field.key, *index) == *key);
    let mut selected = Vec::new();
    match change {
        Change::Selected(keys) if *key == among_key(field.key) => {
            return Some(Used::Selected(keys.clone()));
        }
        Change::Pressed(_) if *key == Key::from(field.key).part(ADD) => {
            let free = free(list, several, None);
            let first = free.iter().find(|choice| choice.shown).or(free.first())?;
            several.among.push(first.place.target());
        }
        Change::Removed(keys) if *key == among_key(field.key) => {
            let gone: Vec<usize> = keys.iter().filter_map(index).collect();
            let mut at = 0..;
            several
                .among
                .retain(|_| at.next().is_none_or(|index| !gone.contains(&index)));
        }
        Change::Moved { item, before } => {
            let from = index(item)?;
            let to = before.as_ref().map(index);
            let to = to.unwrap_or(Some(count))?;
            let one = several.among.remove(from);
            let to = if from < to { to - 1 } else { to };
            several.among.insert(to, one);
            selected.push(item_key(field.key, to));
        }
        Change::Chosen(chosen) if *key == Key::from(field.key).part(OTHERWISE) => {
            several.otherwise = match chosen.as_str() {
                DEFAULT => None,
                _ => Some(Box::new(place::chosen(list, chosen)?)),
            };
        }
        Change::Chosen(chosen) => {
            let index = (0..count).find(|index| item_key(field.key, *index).part(PLACE) == *key)?;
            several.among[index] = place::chosen(list, chosen)?;
        }
        _ => return None,
    }
    Some(Used::Changed(target, selected))
}
