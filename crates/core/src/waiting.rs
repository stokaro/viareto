//! The links that wait until the user chooses a browser for them.
//!
//! Links also come from programs that open them on their own, while nobody is
//! at the computer. So there can be many, and one answer has to be enough for
//! all of them. The same link that came again is no second question.
//!
//! The file keeps the list over a restart. An answer takes its links out of
//! it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::choice::Choice;
use crate::event::Reason;
use crate::link::Link;
use crate::ports::{PortError, Record, Store};
use crate::request::{Source, SourceApp};
use crate::route::{Decision, Question};
use crate::say;
use crate::went::Went;

/// A link that waits.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    /// No other link of the list has or had it.
    pub id: u64,
    pub decision: Decision,
    /// When it came last.
    pub came: SystemTime,
    /// How often it came.
    pub times: usize,
    /// The next answer counts for it.
    pub checked: bool,
    /// The user has seen it and wants to answer later, so no window asks about
    /// it until the user wants to see it again.
    pub put_away: bool,
    /// Where it is open already. The user wants it in another browser too, and
    /// without an answer nothing is lost.
    pub open_in: Option<String>,
}

/// The links that wait, the oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    links: Vec<Waiting>,
    /// The browsers to choose from, as the last question had them.
    choices: Vec<Choice>,
    /// Current availability on this machine, including for earlier shortlists.
    /// The original decisions stay intact if a destination returns.
    available: Option<Vec<Choice>>,
    last: u64,
}

impl List {
    pub fn links(&self) -> &[Waiting] {
        &self.links
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// The links that a window asks about.
    pub fn asked(&self) -> impl Iterator<Item = &Waiting> {
        self.links.iter().filter(|link| !link.put_away)
    }

    pub fn put_away(&self) -> usize {
        self.len() - self.asked().count()
    }

    /// Takes the links out of the way until later. One that is open already
    /// does not come back.
    pub fn put_all_away(&mut self) {
        self.links.retain(|link| link.open_in.is_none());
        for link in &mut self.links {
            link.put_away = true;
        }
    }

    /// Takes these links out of the way, or asks about them again.
    pub fn put_away_these(&mut self, ids: &[u64], put_away: bool) {
        for link in self.links.iter_mut().filter(|link| ids.contains(&link.id)) {
            link.put_away = put_away;
            link.checked = true;
        }
    }

    /// Asks about every link again.
    pub fn bring_back(&mut self) {
        for link in &mut self.links {
            link.put_away = false;
            link.checked = true;
        }
    }

    /// Adds the links of a question.
    pub fn add(&mut self, question: Question, came: SystemTime) {
        self.choices = question.choices;
        for decision in question.decisions {
            self.add_one(decision, came, 1, None);
        }
    }

    /// Adds links that went somewhere, for another browser.
    pub fn add_again(&mut self, links: &[Went], now: SystemTime) {
        for link in links {
            self.add_one(link.decision(), now, 1, link.place.clone());
        }
    }

    fn add_one(
        &mut self,
        decision: Decision,
        came: SystemTime,
        times: usize,
        open_in: Option<String>,
    ) {
        let mut links = self.links.iter_mut();
        // A later click on the original address must not inherit an edit.
        if let Some(same) = links.find(|other| {
            other.decision.link == decision.link && other.decision.wanted() == decision.wanted()
        }) {
            if open_in.is_none() {
                same.times += times;
                same.open_in = None;
            }
            same.came = same.came.max(came);
            // Somebody wants it now.
            if std::mem::take(&mut same.put_away) {
                same.checked = true;
            }
            return;
        }
        self.last += 1;
        self.links.push(Waiting {
            id: self.last,
            decision,
            came,
            times,
            checked: true,
            put_away: false,
            open_in,
        });
    }

    /// Apply a validated edit only to the question the user is answering.
    /// The original address still determines rules and the restart record.
    pub fn apply_edit(&mut self, id: u64, address: Link) {
        if let Some(link) = self.links.iter_mut().find(|link| link.id == id) {
            link.decision.edit(address);
        }
    }

    pub fn check(&mut self, id: u64, checked: bool) {
        for link in self.links.iter_mut().filter(|link| link.id == id) {
            link.checked = checked;
        }
    }

    pub fn check_all(&mut self, checked: bool) {
        for link in &mut self.links {
            link.checked = checked;
        }
    }

    /// The browsers to choose from for any of the links. A short list can
    /// have some that are not in the picker otherwise.
    pub fn choices(&self) -> Vec<Choice> {
        match &self.available {
            Some(available) => within(self.choices.clone(), available),
            None => offered(self.links.iter().map(|link| &link.decision), &self.choices).1,
        }
    }

    /// Constrain all pending answers to destinations that are usable now.
    /// This affects neither the stored links nor their original shortlists.
    pub fn limit_choices(&mut self, available: Option<Vec<Choice>>) {
        // A new list supersedes any filter from an earlier question. A
        // redraw with the same list keeps the worker's running-only filter.
        if self.available != available {
            if let Some(new) = &available {
                self.choices.clone_from(new);
            }
            self.available = available;
        }
    }

    pub fn set_choices(&mut self, choices: Vec<Choice>) {
        self.choices = choices;
    }

    /// The question for a part of the links. The browsers are in it even when
    /// that part is empty.
    pub fn select(&self, wanted: impl Fn(&Waiting) -> bool) -> Question {
        let wanted = self.links.iter().filter(|link| wanted(link));
        let decisions: Vec<Decision> = wanted.map(|link| link.decision.clone()).collect();
        Question {
            choices: self.offered(&decisions),
            decisions,
        }
    }

    /// The browsers for these links: the short list, if all of them have the
    /// same one, or every browser.
    fn offered(&self, decisions: &[Decision]) -> Vec<Choice> {
        let (common, all) = offered(decisions.iter(), &self.choices);
        match &self.available {
            Some(available) => within(common.unwrap_or_else(|| self.choices.clone()), available),
            None => common.unwrap_or(all),
        }
    }

    /// Takes links out of the list.
    pub fn take(&mut self, wanted: impl Fn(&Waiting) -> bool) -> Question {
        let taken = self.links.extract_if(.., |link| wanted(link));
        let decisions: Vec<Decision> = taken.map(|link| link.decision).collect();
        Question {
            choices: self.offered(&decisions),
            decisions,
        }
    }
}

/// A shortlist or a running-only filter can narrow the available choices.
/// If none still match, the user must be able to pick another destination.
fn within(mut choices: Vec<Choice>, available: &[Choice]) -> Vec<Choice> {
    choices.retain(|choice| {
        let target = choice.place.target();
        available
            .iter()
            .any(|entry| entry.place.target().is_same(&target))
    });
    if choices.is_empty() {
        available.to_vec()
    } else {
        choices
    }
}

/// The short list that all of these links have, if they have the same one, and
/// all browsers together with those of the short lists.
fn offered<'a>(
    decisions: impl Iterator<Item = &'a Decision>,
    choices: &[Choice],
) -> (Option<Vec<Choice>>, Vec<Choice>) {
    let mut all = choices.to_vec();
    let mut lists: Vec<&[Choice]> = decisions.map(|decision| &*decision.among).collect();
    lists.dedup();
    for choice in lists.iter().copied().flatten() {
        if !all.iter().any(|other| other.place == choice.place) {
            all.push(choice.clone());
        }
    }
    let common = match lists.as_slice() {
        [one] if !one.is_empty() => Some(one.to_vec()),
        _ => None,
    };
    (common, all)
}

/// A link in the file.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Kept {
    link: Link,
    /// The link as it arrived, if that was another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arrived: Option<Link>,
    /// In milliseconds since 1970 began.
    came: u64,
    #[serde(default = "once")]
    times: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<SourceApp>,
    #[serde(default)]
    put_away: bool,
}

const fn once() -> usize {
    1
}

#[derive(Default, Deserialize, Serialize)]
struct File {
    links: Vec<serde_json::Value>,
}

impl Kept {
    fn new(waiting: &Waiting) -> Kept {
        let decision = &waiting.decision;
        let came = waiting.came.duration_since(UNIX_EPOCH).unwrap_or_default();
        Kept {
            link: decision.link.clone(),
            arrived: Some(&decision.arrived)
                .filter(|arrived| **arrived != decision.link)
                .cloned(),
            came: u64::try_from(came.as_millis()).unwrap_or(u64::MAX),
            times: waiting.times,
            source: decision.source().app().cloned(),
            put_away: waiting.put_away,
        }
    }
}

impl List {
    /// The links that waited when Viareto ended. A file or a line that cannot
    /// be read counts as empty.
    pub fn read(store: &impl Store) -> List {
        let content = store.read(Record::Waiting).ok().flatten();
        let file: File = content
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        let mut list = List::default();
        for line in file.links {
            let Ok(kept) = serde_json::from_value::<Kept>(line) else {
                continue;
            };
            let source = match kept.source {
                Some(app) => Source::Known(app),
                None => Source::Unknown(say!("route-old")),
            };
            let arrived = kept.arrived.unwrap_or_else(|| kept.link.clone());
            let came = UNIX_EPOCH.checked_add(Duration::from_millis(kept.came));
            list.add_one(
                Decision::asked_again(kept.link, arrived, source, Reason::Primary),
                came.unwrap_or(UNIX_EPOCH),
                kept.times.max(1),
                None,
            );
            if let Some(last) = list.links.last_mut() {
                last.put_away = kept.put_away;
            }
        }
        list
    }

    /// Writes the links for the next start.
    pub fn write(&self, store: &impl Store) -> Result<(), PortError> {
        let failed = |error: serde_json::Error| PortError::new(error.to_string());
        let mut file = File::default();
        for link in self.links.iter().filter(|link| link.open_in.is_none()) {
            let line = serde_json::to_value(Kept::new(link)).map_err(failed)?;
            file.links.push(line);
        }
        let content = serde_json::to_vec_pretty(&file).map_err(failed)?;
        store.exclusive(&mut || store.replace(Record::Waiting, &content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeStore;
    use crate::request::Confidence;
    use crate::target::AppId;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn question(links: &[&str]) -> Question {
        let source = Source::Known(SourceApp {
            id: AppId::new("chat"),
            name: "Chat".to_owned(),
            confidence: Confidence::Certain,
        });
        let decision = |link: &&str| {
            let link = Link::parse(link).unwrap();
            Decision::asked_again(link.clone(), link, source.clone(), Reason::Primary)
        };
        Question {
            decisions: links.iter().map(decision).collect(),
            choices: Vec::new(),
        }
    }

    fn links(question: &Question) -> Vec<&str> {
        let decisions = question.decisions.iter();
        decisions.map(|decision| decision.link.as_str()).collect()
    }

    #[test]
    fn another_click_on_the_original_link_does_not_inherit_an_edit() {
        let original = "https://one.example/";
        let changed = "https://two.example/";
        let mut list = List::default();
        list.add(question(&[original]), at(1));
        let id = list.links()[0].id;
        list.apply_edit(id, Link::parse(changed).unwrap());
        list.put_all_away();
        list.add(question(&[original]), at(2));
        list.add(question(&[original]), at(3));
        assert_eq!(list.len(), 2);
        let earlier = &list.links()[0];
        assert_eq!(earlier.decision.wanted().as_str(), changed);
        assert!(earlier.put_away);
        assert_eq!(earlier.decision.link.as_str(), original);
        let later = list.asked().next().unwrap();
        assert_eq!(later.times, 2);
        assert_eq!(later.decision.wanted().as_str(), original);
    }

    #[test]
    fn a_temporary_limit_tracks_changes_without_rewriting_a_pending_shortlist() {
        let system = crate::ports::fake::FakeSystem::with_browsers();
        let all = crate::choice::shown(&Default::default(), &system.browsers.borrow());
        let pair = all[..2].to_vec();
        let outside = all.last().unwrap().clone();
        let mut pending = question(&["https://one.example/", "https://two.example/"]);
        pending.choices = all.clone();
        pending.decisions[0].among = vec![outside.clone(), pair[1].clone()];
        pending.decisions[1].among = vec![outside.clone()];
        let mut list = List::default();
        list.add(pending, at(1));
        let id = list.links()[0].id;
        list.limit_choices(Some(pair.clone()));
        assert_eq!(list.choices(), pair);
        assert_eq!(list.select(|link| link.id == id).choices, pair[1..]);
        assert_eq!(list.select(|link| link.id != id).choices, pair);
        list.set_choices(pair[1..].to_vec());
        list.limit_choices(Some(pair.clone()));
        assert_eq!(list.choices(), pair[1..]);
        assert_eq!(list.select(|_| true).choices, pair[1..]);
        list.limit_choices(Some(all[2..4].to_vec()));
        assert_eq!(list.choices(), all[2..4]);
        list.limit_choices(None);
        list.set_choices(all.clone());
        assert_eq!(
            list.take(|link| link.id != id).choices,
            std::slice::from_ref(&outside)
        );
        assert_eq!(list.take(|_| true).choices, [outside, pair[1].clone()]);
        assert!(list.is_empty());
    }

    #[test]
    fn the_same_link_waits_once() {
        let mut list = List::default();
        list.add(
            question(&["https://a.example/", "https://b.example/"]),
            at(1),
        );
        list.check(1, false);
        list.add(question(&["https://a.example/"]), at(5));
        assert_eq!(list.len(), 2);
        let first = &list.links()[0];
        assert_eq!((first.times, first.came), (2, at(5)));
        // The user has left it out, and it stays out.
        assert!(!first.checked);
        let checked = list.select(|link| link.checked);
        assert_eq!(links(&checked), ["https://b.example/"]);
    }

    #[test]
    fn a_link_that_was_put_away_comes_back_when_it_comes_again() {
        let mut list = List::default();
        list.add(
            question(&["https://a.example/", "https://b.example/"]),
            at(1),
        );
        list.check(1, false);
        list.put_all_away();
        list.add(question(&["https://a.example/"]), at(5));
        let asked: Vec<_> = list.asked().map(|link| (link.id, link.checked)).collect();
        assert_eq!(asked, [(1, true)]);
        list.bring_back();
        assert_eq!((list.asked().count(), list.put_away()), (2, 0));
    }

    #[test]
    fn an_answer_takes_only_its_links() {
        let mut list = List::default();
        list.add(
            question(&["https://a.example/", "https://b.example/"]),
            at(1),
        );
        list.check_all(false);
        list.check(2, true);
        let taken = list.take(|link| link.checked);
        assert_eq!(links(&taken), ["https://b.example/"]);
        assert_eq!(list.len(), 1);
        // A new link never gets the number of one that is gone.
        list.add(question(&["https://c.example/"]), at(2));
        assert_eq!(list.links()[1].id, 3);
    }

    #[test]
    fn the_list_comes_back_after_a_restart() {
        let store = FakeStore::default();
        assert!(List::read(&store).is_empty());
        let mut list = List::default();
        list.add(
            question(&["https://a.example/", "https://b.example/"]),
            at(9),
        );
        list.add(question(&["https://a.example/"]), at(9));
        list.put_all_away();
        list.add(question(&["https://c.example/"]), at(10));
        list.write(&store).unwrap();
        let back = List::read(&store);
        assert_eq!((back.len(), back.put_away()), (3, 2));
        let first = &back.links()[0];
        assert_eq!((first.times, first.came, first.checked), (2, at(9), true));
        assert_eq!(first.decision.source().app().unwrap().name, "Chat");
    }

    #[test]
    fn a_line_that_is_broken_does_not_take_the_others_with_it() {
        let store = FakeStore::default();
        let content = br#"{"links":[{"link":7},{"link":"https://a.example/","came":1}]}"#;
        store.replace(Record::Waiting, content).unwrap();
        assert_eq!(List::read(&store).len(), 1);
        store.replace(Record::Waiting, b"{").unwrap();
        assert!(List::read(&store).is_empty());
    }

    #[test]
    fn a_link_that_is_open_already_is_forgotten_without_an_answer() {
        let link = Link::parse("https://a.example/").unwrap();
        let open = Went {
            id: 1,
            arrived: link.clone(),
            link,
            source: Source::Unknown("nobody said".to_owned()),
            by: Reason::Primary,
            picked: None,
            place: Some("Firefox".to_owned()),
            problem: None,
            deed: None,
            is_private: false,
        };
        let mut list = List::default();
        list.add(question(&["https://b.example/"]), at(0));
        list.add_again(std::slice::from_ref(&open), at(1));
        assert_eq!(list.links()[1].open_in.as_deref(), Some("Firefox"));

        // The file is for links that would get lost.
        let store = FakeStore::default();
        list.write(&store).unwrap();
        assert_eq!(List::read(&store).len(), 1);

        let mut later = list.clone();
        later.put_all_away();
        assert_eq!(later.len(), 1);
        assert_eq!(later.put_away(), 1);

        // Now somebody has clicked it again, and nobody has opened that.
        list.add(question(&["https://a.example/"]), at(2));
        assert_eq!(list.links()[1].open_in, None);
        assert_eq!(list.len(), 2);

        // A link that waits goes on waiting when it is asked for once more.
        list.add_again(&[open], at(3));
        assert_eq!(list.links()[1].open_in, None);
        assert_eq!(list.links()[1].times, 2);
    }
}
