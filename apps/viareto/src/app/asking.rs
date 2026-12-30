//! The links that wait for an answer, and the picker that asks about them.
//!
//! There is one picker for all of them, however they came. It shows a link
//! that comes while it is open. It takes the keyboard only when the user has
//! clicked the link: a program can open one while the user is typing. Escape
//! gives a single link up. Several links only go out of the way, and the menu
//! brings them back.
//!
//! Links that belong in different browsers have a larger window, where each
//! gets a destination of its own. It takes the place of the picker while it is
//! open.

use viareto_core::rules::{HostRule, add_for_host, host_for_rule};
use viareto_core::say;
use viareto_core::target::OpenOptions;
use viareto_core::waiting::Waiting;
use viareto_core::went::Went;

use super::picker::{self, Checked, Progress, Wish};
use super::*;

/// The picker while it is open.
pub struct Asked {
    pub screen: Screen,
    progress: Progress,
    /// Since which frame the user can see a link.
    shown: Vec<(u64, Serial)>,
    /// The links that came while the user was changing one. They wait for the
    /// next question.
    later: Vec<u64>,
}

impl Asked {
    fn new(screen: Screen, progress: Progress, list: &List) -> Asked {
        let mut asked = Asked {
            screen,
            progress,
            shown: Vec::new(),
            later: Vec::new(),
        };
        asked.note(list);
        asked
    }

    /// The user can see every link of the list from now on.
    fn note(&mut self, list: &List) {
        let serial = self.screen.frame().serial;
        for link in list.asked() {
            if !self.shown.iter().any(|(id, _)| *id == link.id) {
                self.shown.push((link.id, serial));
            }
        }
    }

    /// Whether an answer from this frame counts for the link. One that came
    /// at the moment of the answer is not meant.
    fn counts(&self, link: &Waiting, answered: Serial) -> bool {
        let mut shown = self.shown.iter();
        link.checked && shown.any(|(id, since)| *id == link.id && *since <= answered)
    }
}

/// What the file has: every link, how often it came, and whether the user has
/// put it away.
#[derive(Debug, Default, PartialEq)]
pub struct Written(Vec<(u64, usize, bool)>);

impl Written {
    pub fn of(list: &List) -> Written {
        let links = list.links().iter();
        let links = links.filter(|link| link.open_in.is_none());
        let links = links.map(|link| (link.id, link.times, link.put_away));
        Written(links.collect())
    }
}

impl<S: Store> App<S> {
    /// A purchase, refund or change of the shown list can arrive while a
    /// question is open. Keep the links and any text the user has typed.
    pub(super) fn choices_changed(&mut self) {
        let limited = self.seen.edition.limited();
        let shown = self.seen.shown(self.file.settings());
        self.waiting.limit_choices(limited.then(|| shown.clone()));
        if !limited || !self.file.settings().picker.running_only {
            self.waiting.set_choices(shown);
        }
        if let Some(asked) = &mut self.asked {
            asked.progress.without_rules = limited;
            asked.progress.always = false;
        }
        if let Some((each, _)) = &mut self.each {
            each.keep_available(&self.waiting);
        }
        self.draw_picker();
        self.draw_each();
    }

    /// `clicked` is whether the user has just clicked the links, as far as
    /// anybody can tell.
    pub(super) fn ask(&mut self, mut question: Question, clicked: bool) {
        if self.seen.edition.limited() {
            // Access or the order may have changed since the job began.
            // Keep the worker's running-only filter when it has a match.
            self.seen
                .choices(self.file.settings())
                .restrict(&mut question, self.file.settings());
        }
        // Without a choice there is nothing to ask.
        if question.choices.is_empty() || (self.leaving && self.forgets) {
            self.answer(question, None);
            return;
        }
        let known: Vec<u64> = self.waiting.asked().map(|link| link.id).collect();
        let before = known.len();
        if self.seen.edition.limited() {
            self.waiting
                .limit_choices(Some(self.seen.shown(self.file.settings())));
        }
        self.waiting.add(question, self.calendar.now());
        // A list would take the field away from under the user's hands.
        if let Some(asked) = &mut self.asked
            && asked.progress.edit.is_some()
        {
            let new = self.waiting.asked().map(|link| link.id);
            let new: Vec<u64> = new.filter(|id| !known.contains(id)).collect();
            self.waiting.put_away_these(&new, true);
            asked.later.extend(new);
        }
        if self.leaving {
            return;
        }
        if self.each.is_none() && self.asked.is_none() {
            self.open_picker(clicked);
            // Nothing else tells somebody who does not see the window.
            if !clicked {
                let words = picker::count(self.waiting.asked().count());
                self.effects.push(Effect::Say(Surface::Picker, words));
            }
        } else {
            self.expect(clicked);
            self.draw_each();
            self.draw_picker();
            // The window can be behind another one. The same frame again brings
            // it back, and the keyboard with it.
            if clicked {
                self.show_asking_again();
            }
            self.say_count(before);
        }
        self.draw_tray();
    }

    /// From now on the user waits for the picker, and does not only find it on
    /// the screen.
    fn expect(&mut self, is_awaited: bool) {
        if let Some(asked) = &mut self.asked {
            asked.progress.is_awaited |= is_awaited;
        }
    }

    /// The keyboard stays where it is when a further link comes, so a screen
    /// reader has nothing to read.
    fn say_count(&mut self, before: usize) {
        let all = self.waiting.asked().count();
        if all != before && all > 1 {
            let surface = match self.each {
                Some(_) => Surface::Waiting,
                None => Surface::Picker,
            };
            self.effects.push(Effect::Say(surface, picker::count(all)));
        }
    }

    /// Asks about the links that waited when Viareto ended. Now the browsers
    /// are known.
    pub(super) fn ask_again(&mut self) {
        if std::mem::replace(&mut self.has_asked_again, true) {
            return;
        }
        // A new link can have opened the picker by now, with these in it.
        if self.waiting.asked().next().is_none() || self.asked.is_some() || self.leaving {
            return;
        }
        if self.find_choices() {
            self.open_picker(false);
            self.draw_tray();
        }
    }

    /// Whether links wait that the user may not see: they have put them away,
    /// or the picker has opened by itself, perhaps behind another window.
    pub(super) fn reminds(&self) -> bool {
        let asked = self.asked.as_ref();
        let is_unasked = asked.is_some_and(|asked| !asked.progress.is_awaited);
        is_unasked || self.waiting.put_away() > 0
    }

    /// Brings the picker with the waiting links to the front.
    pub(super) fn show_waiting(&mut self) {
        if self.leaving || self.waiting.is_empty() {
            return;
        }
        if !self.find_choices() {
            return;
        }
        if self.waiting.put_away() > 0 {
            self.waiting.bring_back();
        }
        self.show_asking();
    }

    /// Asks for another browser for links that are open already, or that have
    /// not opened anywhere.
    pub(super) fn ask_elsewhere(&mut self, links: &[Went]) {
        if self.leaving || links.is_empty() || !self.find_choices() {
            return;
        }
        self.waiting.add_again(links, self.calendar.now());
        self.show_asking();
    }

    /// Shows the links to a user who has asked for them.
    fn show_asking(&mut self) {
        if let Some(asked) = &mut self.asked {
            asked.progress.edit = None;
        }
        if self.each.is_none() && self.asked.is_none() {
            self.open_picker(true);
        } else {
            self.expect(true);
            self.draw_each();
            self.draw_picker();
            self.show_asking_again();
        }
        self.draw_tray();
    }

    /// The browsers can be others than when the links came.
    fn find_choices(&mut self) -> bool {
        let choices = self.seen.shown(self.file.settings());
        if choices.is_empty() {
            self.tell(say!("picker-nothing"));
            return false;
        }
        self.waiting
            .limit_choices(self.seen.edition.limited().then(|| choices.clone()));
        self.waiting.set_choices(choices);
        true
    }

    fn describe_picker(&self, progress: &Progress) -> Content {
        Content::Picker(picker::describe(
            &self.waiting.select(|link| link.checked && !link.put_away),
            &self.waiting,
            progress,
            self.file.settings(),
            &self.memory,
            self.moment(),
            self.platform,
        ))
    }

    fn open_picker(&mut self, is_awaited: bool) {
        let progress = Progress {
            without_rules: self.seen.edition.limited(),
            is_awaited,
            ..Progress::default()
        };
        match Screen::new(Surface::Picker, self.describe_picker(&progress)) {
            Some(screen) => {
                let frame = Box::new(screen.frame().clone());
                self.effects.push(Effect::Show(frame));
                self.has_prepared = true;
                self.asked = Some(Asked::new(screen, progress, &self.waiting));
            }
            None => self.open_without_picker(),
        }
    }

    /// Opens the links that are not open yet.
    fn open_without_picker(&mut self) {
        let question = self.waiting.take(|link| link.open_in.is_none());
        self.waiting.take(|_| true);
        if !question.decisions.is_empty() {
            self.answer(question, None);
        }
    }

    fn show_asking_again(&mut self) {
        let each = self.each.as_ref().map(|(_, screen)| screen);
        if let Some(screen) = each.or(self.asked.as_ref().map(|asked| &asked.screen)) {
            let frame = Box::new(screen.frame().clone());
            self.effects.push(Effect::Show(frame));
        }
    }

    pub(super) fn draw_picker(&mut self) {
        let Some(asked) = &self.asked else { return };
        let content = self.describe_picker(&asked.progress);
        let Some(asked) = &mut self.asked else { return };
        if let Some(frame) = asked.screen.update(content, None) {
            self.effects.push(Effect::Show(Box::new(frame.clone())));
        }
        asked.note(&self.waiting);
    }

    /// The first picker of a program takes the longest. Once the browsers are
    /// known the shell can do that work before there is a link.
    pub(super) fn prepare_picker(&mut self) {
        if std::mem::replace(&mut self.has_prepared, true) {
            return;
        }
        let question = Question {
            decisions: Vec::new(),
            choices: self.seen.shown(self.file.settings()),
        };
        let progress = Progress {
            without_rules: self.seen.edition.limited(),
            is_awaited: true,
            ..Progress::default()
        };
        let picker = picker::describe(
            &question,
            &List::default(),
            &progress,
            self.file.settings(),
            &self.memory,
            self.moment(),
            self.platform,
        );
        self.effects.push(Effect::Prepare(Box::new(picker)));
    }

    fn answer(&mut self, question: Question, chosen: Option<(Target, OpenOptions)>) {
        let settings = Box::new(self.settings().clone());
        self.start(Job::Answer {
            question,
            chosen,
            settings,
            logged: self.log.is_some(),
        });
    }

    /// Takes the picker off the screen, and asks about the links that are
    /// left. The next question is a new window for the user: it appears at
    /// the pointer and starts with its own focus.
    fn go_on(&mut self) {
        self.bring_later();
        self.asked = None;
        self.effects.push(Effect::Hide(Surface::Picker));
        self.waiting.check_all(true);
        if self.waiting.asked().next().is_some() {
            self.open_picker(true);
        }
        self.draw_tray();
    }

    /// The links that came while the user changed another one are next.
    fn bring_later(&mut self) {
        if let Some(asked) = &mut self.asked {
            let later = std::mem::take(&mut asked.later);
            self.waiting.put_away_these(&later, false);
        }
    }

    /// Escape cancels a single link, even when others wait in the menu.
    pub(super) fn cancel_picker(&mut self) {
        if self.asked.is_none() {
            return;
        }
        if self.waiting.asked().count() > 1 {
            return self.defer_picker();
        }
        self.waiting.take(|link| !link.put_away);
        self.go_on();
    }

    /// Leaving the panel is not consent to discard or open a link.
    pub(super) fn defer_picker(&mut self) {
        if self.asked.take().is_none() {
            return;
        }
        self.waiting.put_all_away();
        self.effects.push(Effect::Hide(Surface::Picker));
        self.draw_tray();
    }

    /// The user changes the link, or wants it back as it was.
    pub(super) fn edit_link(&mut self, text: Option<String>) {
        let Some(asked) = &mut self.asked else { return };
        let problem = |text: &Option<String>| picker::read(text.as_deref()?).err();
        let had = problem(&asked.progress.edit);
        asked.progress.edit = text;
        asked.progress.code = None;
        let has = problem(&asked.progress.edit);
        self.draw_picker();
        // The keyboard stays in the field, so a screen reader hears of it only
        // this way.
        if let Some(problem) = has.filter(|has| had.as_ref() != Some(has)) {
            self.effects.push(Effect::Say(Surface::Picker, problem));
        }
    }

    /// The user looks for a browser by its name.
    pub(super) fn find_choice(&mut self, text: &str) {
        let Some(asked) = &mut self.asked else { return };
        let had = std::mem::replace(&mut asked.progress.text, text.to_owned());
        self.draw_picker();
        if had.trim() == text.trim() {
            return;
        }
        let content = self
            .asked
            .as_ref()
            .map(|asked| &asked.screen.frame().content);
        if let Some(Content::Picker(picker)) = content {
            let words = picker::found_aloud(picker);
            self.effects.push(Effect::Say(Surface::Picker, words));
        }
    }

    pub(super) fn check_in_picker(&mut self, key: &Key, on: bool) {
        if let Some(asked) = &mut self.asked
            && key.as_str() == picker::ALWAYS
        {
            asked.progress.always = on;
            self.draw_picker();
            return;
        }
        match picker::checked(key) {
            Some(Checked::All) => self.waiting.check_all(on),
            Some(Checked::Link(id)) => self.waiting.check(id, on),
            None => return,
        }
        self.draw_picker();
    }

    pub(super) fn picker_used(&mut self, key: &Key, held: &[Modifier], serial: Serial) {
        let Some(asked) = &self.asked else { return };
        let mut question = self.waiting.select(|link| asked.counts(link, serial));
        if key.as_str() == picker::CANCEL_EDIT {
            self.edit_link(None);
            return;
        }
        if key.as_str() == picker::EDIT {
            let link = match (&asked.progress.edit, question.decisions.as_slice()) {
                (None, [one]) => Some(one.wanted().to_string()),
                _ => None,
            };
            self.edit_link(link);
            return;
        }
        if let (Some(text), [one]) = (&asked.progress.edit, question.decisions.as_mut_slice()) {
            match picker::read(text) {
                Ok(link) if key.as_str() == picker::APPLY => {
                    let id = self
                        .waiting
                        .asked()
                        .find(|link| asked.counts(link, serial))
                        .map(|link| link.id);
                    if let Some(id) = id {
                        self.waiting.apply_edit(id, link);
                        self.edit_link(None);
                    }
                    return;
                }
                Ok(link) => one.edit(link),
                Err(problem) => {
                    self.effects.push(Effect::Say(Surface::Picker, problem));
                    return;
                }
            }
        }
        if key.as_str() == picker::CODE {
            if let ([one], Some(asked)) = (question.decisions.as_slice(), &mut self.asked) {
                let old = asked.progress.code.take();
                asked.progress.code = picker::code_of(one.wanted(), old.as_ref());
                self.draw_picker();
            }
            return;
        }
        let wish = picker::wish(&question, key, held, self.platform);
        match wish {
            Some(Wish::Each) => self.open_each(),
            // The picker says that a link has to be checked first.
            _ if question.decisions.is_empty() => {}
            Some(Wish::Open {
                target,
                options,
                always,
            }) => {
                if !self.seen.edition.limited() && (always || asked.progress.always) {
                    self.make_rule(&question, &target, options.new_window);
                }
                self.note_choice(&question, &target);
                self.take_answered(serial);
                self.go_on();
                self.answer(question, Some((target, options)));
            }
            Some(Wish::Discard) => {
                self.take_answered(serial);
                self.go_on();
            }
            Some(Wish::Copy(text)) => {
                self.start(Job::Copy(text));
                // Several links stay until they are opened or discarded.
                if self.waiting.asked().count() == 1 {
                    self.take_answered(serial);
                    self.go_on();
                }
            }
            Some(Wish::Nothing) | None => {}
        }
    }

    // The window with a destination for each link.

    fn open_each(&mut self) {
        let each = Each::default();
        let content = each.describe(&self.waiting, &*self.calendar);
        let Some(screen) = Screen::new(Surface::Waiting, content) else {
            return;
        };
        if self.asked.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Picker));
        }
        let frame = Box::new(screen.frame().clone());
        self.effects.push(Effect::Show(frame));
        self.each = Some((each, screen));
    }

    pub(super) fn draw_each(&mut self) {
        let Some((each, screen)) = &mut self.each else {
            return;
        };
        let content = each.describe(&self.waiting, &*self.calendar);
        if let Some(frame) = screen.update(content, None) {
            self.effects.push(Effect::Show(Box::new(frame.clone())));
        }
    }

    /// The links without an answer go on waiting, and the menu has them.
    pub(super) fn close_each(&mut self) {
        if self.each.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Waiting));
        }
        self.waiting.put_all_away();
        self.draw_tray();
    }

    pub(super) fn each_used(&mut self, key: &Key, change: &Change) {
        let Some((each, _)) = &mut self.each else {
            return;
        };
        match each.used(key, change, &self.waiting) {
            each::Wish::Nothing => self.draw_each(),
            each::Wish::Close => self.close_each(),
            each::Wish::Send => {
                let sent = each.sent(&self.waiting);
                for (links, target) in sent {
                    let question = self.waiting.take(|link| links.contains(&link.id));
                    if let Some(target) = target {
                        self.note_choice(&question, &target);
                        self.answer(question, Some((target, OpenOptions::default())));
                    }
                }
                self.close_each();
            }
        }
    }

    fn take_answered(&mut self, serial: Serial) {
        if let Some(asked) = &self.asked {
            self.waiting.take(|link| asked.counts(link, serial));
        }
    }

    /// Writes the links down as long as they could get lost: when there are
    /// several, and when the program ends. One question on the screen leaves
    /// no trace on the disk.
    pub(super) fn keep_waiting(&mut self) {
        let keeps = self.leaving || self.waiting.put_away() > 0 || self.waiting.len() > 1;
        let list = if keeps {
            self.waiting.clone()
        } else {
            List::default()
        };
        let written = Written::of(&list);
        if written == self.written || (self.forgets && !self.leaving) {
            return;
        }
        // The user has heard about it, and nothing has changed since. The end
        // of the program is worth another try.
        if !self.leaving && self.not_written.as_ref() == Some(&written) {
            return;
        }
        let result = if self.forgets {
            Err(say!("picker-deleted"))
        } else {
            let result = list.write(self.file.store());
            result.map_err(|error| error.to_string())
        };
        match result {
            Ok(()) => {
                self.written = written;
                self.not_written = None;
            }
            // The last chance for them to open.
            Err(_) if self.leaving => {
                self.written = written;
                self.open_without_picker();
            }
            Err(error) => {
                self.not_written = Some(written);
                self.tell(say!("waiting-not-written", error = error.to_string()));
            }
        }
    }

    /// The next picker for these sites starts there.
    fn note_choice(&mut self, question: &Question, target: &Target) {
        if !self.settings().picker.last_choice {
            return;
        }
        let decisions = question.decisions.iter();
        let hosts = decisions.filter_map(|decision| host_for_rule(&decision.link));
        self.remember(|memory| hosts.for_each(|host| memory.choose(host, target)));
    }

    fn make_rule(&mut self, question: &Question, target: &Target, new_window: bool) {
        let Some(host) = picker::host(question).map(str::to_owned) else {
            return;
        };
        let matched = picker::asking_rule(question).map(str::to_owned);
        let place = picker::name_of(question, target);
        let mode = self.moment().in_force(self.file.settings()).mode.id;
        let mut result = HostRule::Exists;
        let saved = self.file.update(|settings| {
            result = add_for_host(
                &mut settings.rules,
                &host,
                target.clone(),
                new_window,
                matched.as_deref(),
                &mode,
            );
        });
        match (saved, result) {
            (Err(error), _) => self.tell(say!(
                "site-rule-failed",
                host = host,
                error = error.to_string()
            )),
            (Ok(()), HostRule::Added) => {
                self.inform(say!("site-rule-new", host = host, place = place));
            }
            (Ok(()), HostRule::Changed) => {
                self.inform(say!("site-rule-changed", host = host, place = place));
            }
            (Ok(()), HostRule::Exists) => {
                self.inform(say!("site-rule-same", host = host, place = place));
            }
        }
    }
}
