//! The links that opened lately, for a user who wants to keep them.
//!
//! The option is off at first, and while it is off nobody calls [`add`]. A
//! link that opened in a private window is never kept: the user chose that
//! window to leave no trace.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::link::Link;
use crate::ports::{PortError, Record, Store};
use crate::request::SourceApp;
use crate::route::Opened;
use crate::target::{Extra, Target};

/// The history holds this many links. The oldest goes first.
pub const MOST: usize = 100;

const ENTRIES: &str = "links";

/// A link that opened.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Entry {
    /// No other entry of the history has it.
    pub id: u64,
    /// When it opened, in milliseconds since 1970 began.
    pub opened: u64,
    /// The link after everything that changed it, in a form for a browser.
    pub link: Link,
    /// The link as it arrived, if that was another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrived: Option<Link>,
    /// The app of the click, if the system named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceApp>,
    /// `None` for the app that takes the link's own scheme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// What the destination was called then.
    pub name: String,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Entry {
    pub fn time(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(self.opened)
    }
}

/// What the file holds. An entry that cannot be read is left out, and so is
/// one with the identity of another.
struct File {
    fields: Map<String, Value>,
    entries: Vec<Entry>,
}

fn parse(content: &[u8]) -> Option<File> {
    let mut fields: Map<String, Value> = serde_json::from_slice(content).ok()?;
    let Value::Array(entries) = fields.remove(ENTRIES)? else {
        return None;
    };
    let mut once: Vec<Entry> = Vec::with_capacity(entries.len());
    for entry in entries {
        // Somebody may have edited the file and copied an entry.
        if let Ok(entry) = serde_json::from_value::<Entry>(entry)
            && !once.iter().any(|other| other.id == entry.id)
        {
            once.push(entry);
        }
    }
    Some(File {
        fields,
        entries: once,
    })
}

/// The kept links, the newest first. A file that is broken counts as empty.
pub fn read(store: &impl Store) -> Result<Vec<Entry>, PortError> {
    let content = store.read(Record::History)?;
    Ok(content
        .and_then(|content| parse(&content))
        .map_or_else(Vec::new, |file| file.entries))
}

/// Changes the history while no other program of Viareto does. Nothing is
/// written when nothing changes.
fn change(store: &impl Store, edit: impl Fn(&mut Vec<Entry>)) -> Result<(), PortError> {
    store.exclusive(&mut || {
        let content = store.read(Record::History)?;
        let is_there = content.is_some();
        let file = content.and_then(|content| parse(&content));
        let is_broken = is_there && file.is_none();
        let File {
            mut fields,
            mut entries,
        } = file.unwrap_or(File {
            fields: Map::new(),
            entries: Vec::new(),
        });
        let before = entries.clone();
        edit(&mut entries);
        if entries == before {
            return Ok(());
        }
        if is_broken {
            store.set_aside(Record::History)?;
        }
        let failed = |error: serde_json::Error| PortError::new(error.to_string());
        fields.insert(
            ENTRIES.to_owned(),
            serde_json::to_value(entries).map_err(failed)?,
        );
        let content = serde_json::to_vec_pretty(&fields).map_err(failed)?;
        store.replace(Record::History, &content)
    })
}

/// Keeps the links that have just opened. The last of them is the newest.
pub fn add(store: &impl Store, now: SystemTime, opened: &[Opened]) -> Result<(), PortError> {
    let time = now.duration_since(UNIX_EPOCH).map_or(0, |time| {
        u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
    });
    let is_private = |link: &&Opened| matches!(link.target, Some(Target::Private(_)));
    let kept: Vec<&Opened> = opened.iter().filter(|link| !is_private(link)).collect();
    change(store, |entries| {
        for link in &kept {
            let last = entries.iter().map(|entry| entry.id).max();
            entries.insert(
                0,
                Entry {
                    id: last.map_or(1, |last| last.saturating_add(1)),
                    opened: time,
                    link: link.link.clone(),
                    arrived: Some(&link.arrived)
                        .filter(|arrived| **arrived != link.link)
                        .cloned(),
                    source: link.source.app().cloned(),
                    target: link.target.clone(),
                    name: link.name.clone(),
                    extra: Extra::new(),
                },
            );
        }
        entries.truncate(MOST);
    })
}

/// Forgets these links.
pub fn remove(store: &impl Store, ids: &[u64]) -> Result<(), PortError> {
    change(store, |entries| {
        entries.retain(|entry| !ids.contains(&entry.id));
    })
}

/// Forgets every link.
pub fn clear(store: &impl Store) -> Result<(), PortError> {
    change(store, Vec::clear)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Reason;
    use crate::ports::fake::FakeStore;
    use crate::request::{Confidence, Source};

    const NOON: SystemTime = UNIX_EPOCH;

    fn opened(link: &str) -> Opened {
        let link = Link::parse(link).unwrap();
        Opened {
            arrived: link.clone(),
            link,
            target: Some(Target::browser("firefox")),
            name: "Firefox".to_owned(),
            source: Source::Unknown("nobody said".to_owned()),
            by: Reason::Primary,
            picked: None,
            problem: None,
        }
    }

    fn links(store: &FakeStore) -> Vec<String> {
        let entries = read(store).unwrap();
        entries.iter().map(|entry| entry.link.to_string()).collect()
    }

    #[test]
    fn it_keeps_the_newest_links_and_drops_the_oldest() {
        let store = FakeStore::default();
        for number in 0..MOST + 5 {
            let link = opened(&format!("https://a.example/{number}"));
            add(&store, NOON, &[link]).unwrap();
        }
        let links = links(&store);
        assert_eq!(links.len(), MOST);
        assert_eq!(links[0], format!("https://a.example/{}", MOST + 4));
        assert_eq!(links[MOST - 1], "https://a.example/5");
    }

    #[test]
    fn an_entry_comes_back_as_it_was() {
        let store = FakeStore::default();
        let source = SourceApp {
            id: "org.example.mail".into(),
            name: "Mail".to_owned(),
            confidence: Confidence::Certain,
        };
        let mut link = opened("https://a.example/?q=1#there");
        link.arrived = Link::parse("https://t.example/1").unwrap();
        link.source = Source::Known(source.clone());
        link.target = Some(Target::profile("chrome", "Profile 1"));
        let time = UNIX_EPOCH + Duration::from_millis(1_790_000_000_123);
        add(&store, time, &[link.clone()]).unwrap();
        let entry = read(&store).unwrap().remove(0);
        assert_eq!(entry.time(), time);
        assert_eq!((entry.link, entry.arrived), (link.link, Some(link.arrived)));
        assert_eq!(entry.source, Some(source));
        assert_eq!(entry.target, link.target);
    }

    #[test]
    fn a_private_window_leaves_no_trace() {
        let store = FakeStore::default();
        let mut link = opened("https://a.example/");
        link.target = Some(Target::private("firefox"));
        add(&store, NOON, &[link]).unwrap();
        assert_eq!(store.content(Record::History), None);
    }

    #[test]
    fn links_go_one_by_one_or_all_at_once() {
        let store = FakeStore::default();
        let three = ["1", "2", "3"].map(|name| opened(&format!("https://{name}.example/")));
        add(&store, NOON, &three).unwrap();
        let ids: Vec<u64> = read(&store).unwrap().iter().map(|entry| entry.id).collect();
        assert_eq!(ids, [3, 2, 1]);
        remove(&store, &[2, 9]).unwrap();
        assert_eq!(links(&store), ["https://3.example/", "https://1.example/"]);
        clear(&store).unwrap();
        assert_eq!(links(&store), Vec::<String>::new());
        let content = store.content(Record::History).unwrap();
        assert!(!content.contains("example"), "{content}");
    }

    #[test]
    fn a_broken_file_is_kept_aside_and_a_broken_entry_left_out() {
        let store = FakeStore::default();
        store.replace(Record::History, b"{").unwrap();
        assert_eq!(read(&store).unwrap(), []);
        add(&store, NOON, &[opened("https://a.example/")]).unwrap();
        assert_eq!(links(&store), ["https://a.example/"]);
        assert_eq!(store.files.borrow().len(), 2);

        let content = store.content(Record::History).unwrap();
        let mut fields: Map<String, Value> = serde_json::from_str(&content).unwrap();
        fields.insert("later".to_owned(), Value::Bool(true));
        fields[ENTRIES]
            .as_array_mut()
            .unwrap()
            .push(Value::Bool(true));
        store
            .replace(Record::History, &serde_json::to_vec(&fields).unwrap())
            .unwrap();
        add(&store, NOON, &[opened("https://b.example/")]).unwrap();
        assert_eq!(links(&store), ["https://b.example/", "https://a.example/"]);
        assert!(store.content(Record::History).unwrap().contains("later"));
    }
}
