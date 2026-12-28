//! Where the last links went, for the notice about them and for the menu.
//!
//! All of this stays in memory. The history keeps links on the disk, and only
//! for a user who wants that.

use std::time::{Duration, SystemTime};

use crate::event::Reason;
use crate::link::Link;
use crate::request::Source;
use crate::route::{Closed, Decision, Deed, Lost, Opened, Picked};
use crate::rules::host_for_rule;
use crate::say;
use crate::settings::{Level, Settings};
use crate::target::Target;

/// The menu shows this many links.
pub const MOST: usize = 5;

/// A notice comes this long after its first link, with every link of that
/// time.
pub const GATHER: Duration = Duration::from_secs(1);

/// A link that comes this soon after the last one belongs to the same notice.
const MOMENT: Duration = Duration::from_secs(3);

/// What became of a link.
#[derive(Clone, Debug, PartialEq)]
pub struct Went {
    /// No other link of [`Trace`] has or had it.
    pub id: u64,
    pub arrived: Link,
    /// The last form of the link that a browser can open.
    pub link: Link,
    pub source: Source,
    pub by: Reason,
    /// Why it was this one of several browsers.
    pub picked: Option<Picked>,
    /// The name of the place. `None` when the link has not opened.
    pub place: Option<String>,
    /// What a rule did with it in place of opening it.
    pub deed: Option<Deed>,
    pub problem: Option<String>,
    /// It opened in a private window, which the user chose to leave no trace.
    pub is_private: bool,
}

/// The two notices. They do not take each other's place, so a link that opens
/// well does not hide an earlier failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The links went where they should.
    Opened,
    /// Something failed on the way of at least one link.
    Problem,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Problem, Kind::Opened];

    pub fn of(links: &[Went]) -> Kind {
        match links.iter().any(|link| link.problem.is_some()) {
            true => Kind::Problem,
            false => Kind::Opened,
        }
    }
}

impl Went {
    fn opened(id: u64, opened: Opened) -> Went {
        Went {
            id,
            arrived: opened.arrived,
            link: opened.link,
            source: opened.source,
            by: opened.by,
            picked: opened.picked,
            place: Some(opened.name),
            deed: None,
            problem: opened.problem,
            is_private: matches!(opened.target, Some(Target::Private(_))),
        }
    }

    fn lost(id: u64, lost: Lost) -> Went {
        Went {
            id,
            arrived: lost.arrived,
            link: lost.link,
            source: lost.source,
            by: lost.by,
            picked: None,
            place: None,
            deed: None,
            problem: Some(lost.error),
            is_private: false,
        }
    }

    fn closed(id: u64, closed: Closed) -> Went {
        Went {
            id,
            arrived: closed.arrived,
            link: closed.link,
            source: closed.source,
            by: closed.by,
            picked: None,
            place: None,
            deed: Some(closed.deed),
            problem: None,
            is_private: false,
        }
    }

    /// The rule that chose the place.
    pub fn rule(&self) -> Option<(&str, &str)> {
        match &self.by {
            Reason::Rule { id, name } => Some((id, name)),
            _ => None,
        }
    }

    /// The link in the words of a notice, which other people may see. `full`
    /// is whether the user wants the whole address there.
    pub fn address(&self, full: bool) -> String {
        if self.is_private {
            say!("address-hidden")
        } else if full {
            self.link.to_string()
        } else if self.link.is_file() {
            say!("address-file")
        } else {
            let host = host_for_rule(&self.link);
            host.map_or_else(|| say!("address-hidden"), str::to_owned)
        }
    }

    /// Whether the user wants a notice for it.
    fn is_wanted(&self, settings: &Settings) -> bool {
        let is_quiet = || {
            let mut rules = settings.rules.iter();
            self.rule()
                .is_some_and(|(id, _)| rules.any(|rule| rule.id == id && rule.quiet))
        };
        match (settings.notices.links, &self.problem) {
            (Level::Never, _) => false,
            (_, Some(_)) => true,
            // Without a word it would look as if nothing had happened.
            _ if self.deed.is_some() => !is_quiet(),
            (Level::Failures, None) => false,
            (Level::Rules, None) => {
                let by_rule = matches!(self.by, Reason::Rule { .. } | Reason::Service { .. });
                by_rule && !is_quiet()
            }
            (Level::Every, None) => !is_quiet(),
        }
    }

    /// The question for a user who wants the link in another browser too.
    pub(crate) fn decision(&self) -> Decision {
        Decision::asked_again(
            self.link.clone(),
            self.arrived.clone(),
            self.source.clone(),
            self.by.clone(),
        )
    }
}

/// The links that share a notice, also when only some of them failed: macOS
/// shows only the last one of two notices, and Windows shows the second one
/// late.
#[derive(Debug, Default)]
struct Moment {
    links: Vec<Went>,
    /// When something happened to it.
    last: Option<SystemTime>,
    /// The notice comes when the time to gather is over.
    is_due: bool,
    /// The notice that some of the links have already.
    shown: Option<Kind>,
}

/// The links that went somewhere lately.
#[derive(Debug, Default)]
pub struct Trace {
    /// The newest first.
    recent: Vec<Went>,
    moment: Moment,
    /// The links of the last notice of each kind, until the user answers it.
    opened: Vec<Went>,
    problems: Vec<Went>,
    last: u64,
}

impl Trace {
    fn told_mut(&mut self, kind: Kind) -> &mut Vec<Went> {
        match kind {
            Kind::Opened => &mut self.opened,
            Kind::Problem => &mut self.problems,
        }
    }

    pub fn opened(&mut self, opened: Opened, settings: &Settings, now: SystemTime) {
        self.last += 1;
        self.add(Went::opened(self.last, opened), settings, now);
    }

    pub fn closed(&mut self, closed: Closed, settings: &Settings, now: SystemTime) {
        self.last += 1;
        self.add(Went::closed(self.last, closed), settings, now);
    }

    pub fn lost(&mut self, lost: Lost, settings: &Settings, now: SystemTime) {
        self.last += 1;
        self.add(Went::lost(self.last, lost), settings, now);
    }

    fn add(&mut self, went: Went, settings: &Settings, now: SystemTime) {
        if !went.is_private {
            self.recent.retain(|other| other.link != went.link);
            self.recent.insert(0, went.clone());
            self.recent.truncate(MOST);
        }
        if !went.is_wanted(settings) {
            return;
        }
        let moment = &mut self.moment;
        // The clock can go back, and then nobody knows how long it was.
        let since = moment.last.and_then(|last| now.duration_since(last).ok());
        if !moment.is_due && since.is_none_or(|since| since > MOMENT) {
            *moment = Moment::default();
        }
        moment.links.push(went);
        moment.last = Some(now);
        moment.is_due = true;
    }

    /// Whether [`GATHER`] has to be waited for.
    pub fn is_due(&self) -> bool {
        self.moment.is_due
    }

    /// The time to gather is over. Returns the notice that is to be shown.
    pub fn gathered(&mut self, now: SystemTime) -> Option<Kind> {
        let moment = &mut self.moment;
        if !std::mem::take(&mut moment.is_due) {
            return None;
        }
        moment.last = Some(now);
        let (links, kind) = (moment.links.clone(), Kind::of(&moment.links));
        // A failure came after the notice, and the new one has all the links.
        let before = moment.shown.replace(kind).filter(|before| *before != kind);
        if let Some(before) = before {
            self.told_mut(before).clear();
        }
        *self.told_mut(kind) = links;
        Some(kind)
    }

    /// The links of the last notice of this kind. Without any the notice has
    /// nothing to say any more.
    pub fn told(&self, kind: Kind) -> &[Went] {
        match kind {
            Kind::Opened => &self.opened,
            Kind::Problem => &self.problems,
        }
    }

    /// The user has answered the notice, so the next link starts a new one.
    pub fn answered(&mut self, kind: Kind) -> Vec<Went> {
        let links = std::mem::take(self.told_mut(kind));
        let moment = &mut self.moment;
        if moment.shown == Some(kind) {
            moment.shown = None;
            let is_answered = |link: &Went| links.iter().any(|other| other.id == link.id);
            moment.links.retain(|link| !is_answered(link));
        }
        links
    }

    /// The last links, the newest first.
    pub fn recent(&self) -> &[Went] {
        &self.recent
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;
    use crate::rules::Rule;

    fn at(milliseconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(milliseconds)
    }

    fn by(id: &str) -> Reason {
        Reason::Rule {
            id: id.to_owned(),
            name: id.to_uppercase(),
        }
    }

    fn opened(link: &str, by: Reason, problem: Option<&str>) -> Opened {
        let link = Link::parse(link).unwrap();
        Opened {
            arrived: link.clone(),
            link,
            target: Some(Target::browser("firefox")),
            name: "Firefox".to_owned(),
            source: Source::Unknown("nobody said".to_owned()),
            by,
            picked: None,
            problem: problem.map(str::to_owned),
        }
    }

    fn hosts(links: &[Went]) -> Vec<String> {
        links.iter().map(|link| link.address(false)).collect()
    }

    fn settings(links: Level) -> Settings {
        let mut settings = Settings::default();
        settings.notices.links = links;
        for id in ["work", "quiet"] {
            let mut rule = Rule::new(id, id, Target::browser("firefox"));
            rule.quiet = id == "quiet";
            settings.rules.push(rule);
        }
        settings
    }

    #[test]
    fn the_level_and_the_rule_decide_about_a_notice() {
        let service = Reason::Service {
            key: "zoom".to_owned(),
            name: "Zoom".to_owned(),
        };
        let fallback = Reason::Fallback {
            from: "the picker".to_owned(),
            error: "the screen is locked".to_owned(),
        };
        let cases = [
            // by, problem, never, failures, rules, every
            (by("work"), None, [false, false, true, true]),
            (by("quiet"), None, [false, false, false, false]),
            (by("gone"), None, [false, false, true, true]),
            (service, None, [false, false, true, true]),
            (Reason::Primary, None, [false, false, false, true]),
            (Reason::Chosen, None, [false, false, false, true]),
            (Reason::Requested, None, [false, false, false, true]),
            (fallback, None, [false, false, false, true]),
            (by("work"), Some("gone"), [false, true, true, true]),
            (by("quiet"), Some("gone"), [false, true, true, true]),
            (Reason::Chosen, Some("gone"), [false, true, true, true]),
        ];
        let levels = [Level::Never, Level::Failures, Level::Rules, Level::Every];
        for (by, problem, wanted) in cases {
            for (level, wanted) in levels.into_iter().zip(wanted) {
                let mut trace = Trace::default();
                let link = opened("https://a.example/", by.clone(), problem);
                trace.opened(link, &settings(level), at(0));
                assert_eq!(trace.is_due(), wanted, "{by:?} {problem:?} {level:?}");
                // The menu has it in any case.
                assert_eq!(trace.recent().len(), 1);
            }
        }
    }

    #[test]
    fn links_of_a_moment_share_a_notice() {
        let settings = settings(Level::Every);
        let mut trace = Trace::default();
        let link = |number| opened(&format!("https://{number}.example/"), Reason::Primary, None);
        trace.opened(link(1), &settings, at(0));
        trace.opened(link(2), &settings, at(900));
        assert_eq!(trace.gathered(at(1000)), Some(Kind::Opened));
        assert_eq!(trace.told(Kind::Opened).len(), 2);
        assert!(!trace.is_due());
        assert_eq!(trace.gathered(at(1000)), None);

        // Soon after, so the same notice comes again and has all three.
        trace.opened(link(3), &settings, at(3900));
        assert_eq!(trace.gathered(at(4900)), Some(Kind::Opened));
        assert_eq!(trace.told(Kind::Opened).len(), 3);

        trace.opened(link(4), &settings, at(8000));
        assert_eq!(trace.gathered(at(9000)), Some(Kind::Opened));
        assert_eq!(trace.told(Kind::Opened).len(), 1);

        // The clock went back.
        trace.opened(link(5), &settings, at(5000));
        trace.gathered(at(6000));
        assert_eq!(hosts(trace.told(Kind::Opened)), ["5.example"]);
    }

    #[test]
    fn an_answer_is_about_the_links_that_the_notice_had() {
        let settings = settings(Level::Every);
        let mut trace = Trace::default();
        let link = |number| opened(&format!("https://{number}.example/"), Reason::Primary, None);
        trace.opened(link(1), &settings, at(0));
        trace.gathered(at(1000));
        // The next one is already there, but the notice does not have it yet.
        trace.opened(link(2), &settings, at(1500));
        assert_eq!(hosts(&trace.answered(Kind::Opened)), ["1.example"]);
        assert!(trace.told(Kind::Opened).is_empty());
        assert_eq!(trace.gathered(at(2500)), Some(Kind::Opened));
        assert_eq!(hosts(trace.told(Kind::Opened)), ["2.example"]);
    }

    #[test]
    fn a_failure_makes_the_notice_of_its_moment_one_about_a_problem() {
        let settings = settings(Level::Rules);
        let mut trace = Trace::default();
        let link = |name, problem| opened(&format!("https://{name}.example/"), by("work"), problem);
        trace.opened(link("a", None), &settings, at(0));
        assert_eq!(trace.gathered(at(1000)), Some(Kind::Opened));
        // The notice from before would say again what this one says.
        trace.opened(link("b", Some("gone")), &settings, at(2000));
        let third = Link::parse("https://c.example/").unwrap();
        let lost = Lost {
            arrived: third.clone(),
            link: third,
            source: Source::Unknown("nobody said".to_owned()),
            by: Reason::Primary,
            error: "no browser is installed".to_owned(),
        };
        trace.lost(lost, &settings, at(2000));
        assert_eq!(trace.gathered(at(3000)), Some(Kind::Problem));
        assert!(trace.told(Kind::Opened).is_empty());
        let places: Vec<_> = trace
            .told(Kind::Problem)
            .iter()
            .map(|link| link.place.as_deref())
            .collect();
        assert_eq!(places, [Some("Firefox"), Some("Firefox"), None]);

        // Later links that open do not take the failure away.
        trace.opened(link("d", None), &settings, at(9000));
        assert_eq!(trace.gathered(at(10_000)), Some(Kind::Opened));
        assert_eq!(hosts(trace.told(Kind::Opened)), ["d.example"]);
        assert_eq!(trace.told(Kind::Problem).len(), 3);
    }

    #[test]
    fn the_menu_has_the_last_links_once_and_no_private_one() {
        let settings = Settings::default();
        let mut trace = Trace::default();
        for number in [1, 2, 3, 4, 5, 6, 3] {
            let link = opened(&format!("https://{number}.example/"), Reason::Primary, None);
            trace.opened(link, &settings, at(0));
        }
        let mut private = opened("https://secret.example/", Reason::Primary, None);
        private.target = Some(Target::private("firefox"));
        trace.opened(private, &settings, at(0));
        assert_eq!(
            hosts(trace.recent()),
            [
                "3.example",
                "6.example",
                "5.example",
                "4.example",
                "2.example"
            ]
        );
    }

    #[test]
    fn a_notice_does_not_name_more_than_the_user_wants() {
        let address = |link: &str, full| {
            let opened = opened(link, Reason::Primary, None);
            Went::opened(1, opened).address(full)
        };
        let long = "https://www.a.example/path?token=1";
        assert_eq!(address(long, false), "a.example");
        assert_eq!(address(long, true), long);
        assert_eq!(address("file:///home/me/letter.html", false), "A file");
        assert_eq!(address("mailto:me@a.example", false), "A link");

        let mut private = opened(long, Reason::Primary, None);
        private.target = Some(Target::private("firefox"));
        assert_eq!(Went::opened(1, private).address(true), "A link");
    }
}
