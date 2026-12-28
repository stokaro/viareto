//! Pictures for the panel are made on the GUI thread. Most entries
//! need only the name in the desktop's icon theme.

use std::path::PathBuf;

use serde_json::json;
use viareto_ui_model::{Badge, Icon, MARK};

use crate::native::picture;
use crate::panel::{Item, Sent};
use crate::signs::{sign, write_signs};
use crate::views;

pub(crate) fn folder() -> PathBuf {
    gio::glib::user_runtime_dir().join("viareto-icons")
}

pub(crate) fn prepare() {
    if let Err(error) = write_signs(&folder()) {
        eprintln!("viareto: could not write tray icons: {error}");
    }
}

fn name(icon: &Icon, marked: bool) -> String {
    match icon {
        Icon::Viareto(key) => sign(key, marked).to_owned(),
        _ => views::icon(Some(icon)),
    }
}

pub(crate) fn sent(icon: Option<&Icon>, badge: Option<&Badge>) -> Sent {
    let Some(icon) = icon else {
        return Sent::default();
    };
    let name = name(icon, false);
    if badge.is_none() && !name.starts_with("file:") {
        return Sent {
            name,
            ..Sent::default()
        };
    }
    let spec = json!({"icon":name, "badge":views::badge(badge)});
    Sent {
        name: String::new(),
        data: picture(&spec.to_string(), 32, true),
    }
}

pub(crate) fn item(icon: &Icon, marked: bool) -> Item {
    let name = name(icon, marked);
    if matches!(icon, Icon::Viareto(_)) || (!marked && !name.starts_with("file:")) {
        return Item {
            name,
            pictures: Vec::new(),
        };
    }
    let mark = marked.then(|| {
        json!({
            "x":MARK.middle.0,"y":MARK.middle.1,"radius":MARK.radius,"free":MARK.free
        })
    });
    let spec = json!({"icon":name, "mark":mark}).to_string();
    let pictures = [24, 32, 64]
        .into_iter()
        .map(|side| (side, picture(&spec, side, false)))
        .collect();
    Item {
        name: String::new(),
        pictures,
    }
}
