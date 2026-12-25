//! Where the last links went, for the notice about them and for the menu.
//!
//! All of this stays in memory. The history keeps links on the disk, and only
//! for a user who wants that.

use std::time::{Duration, SystemTime};

use crate::event::Reason;
use crate::link::Link;
use crate::request::Source;
use crate::route::{Decision, Lost, Opened};
use crate::rules::host_for_rule;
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
    /// The name of the place. `None` when the link has not opened.
    pub place: Option<String>,
    pub problem: Option<String>,
    /// It opened in a private window, which the user chose to leave no trace.
    pub is_private: bool,
}

/// The two notices. They do not take each other's place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The links went where they should.
    Opened,
    /// Something failed on the way.
    Problem,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Problem, Kind::Opened];
}

impl Went {
    fn opened(id: u64, opened: Opened) -> Went {
        Went {
            id,
            arrived: opened.arrived,
            link: opened.link,
            source: opened.source,
            by: opened.by,
            place: Some(opened.name),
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
            place: None,
            problem: Some(lost.error),
            is_private: false,
        }
    }

    pub fn kind(&self) -> Kind {
        match self.problem {
            Some(_) => Kind::Problem,
            None => Kind::Opened,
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
            "A link".to_owned()
        } else if full {
            self.link.to_string()
        } else if self.link.is_file() {
            "A file".to_owned()
        } else {
            let host = host_for_rule(&self.link);
            host.map_or_else(|| "A link".to_owned(), str::to_owned)
        }
    }

    /// Whether the user wants a notice for it.
    fn is_wanted(&self, settings: &Settings) -> bool {
        let is_quiet = || {
            let mut rules = settings.rules.iter();
            self.rule()
                .is_some_and(|(id, _)| rules.any(|rule| rule.id == id && rule.quiet))
        };
        match (settings.notices.links, self.kind()) {
            (Level::Never, _) => false,
            (_, Kind::Problem) => true,
            (Level::Failures, Kind::Opened) => false,
            (Level::Rules, Kind::Opened) => {
                let by_rule = matches!(self.by, Reason::Rule { .. } | Reason::Service { .. });
                by_rule && !is_quiet()
            }
            (Level::Every, Kind::Opened) => !is_quiet(),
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

/// The links of one notice.
#[derive(Debug, Default)]
struct Heap {
    links: Vec<Went>,
    /// When something happened to it.
    last: Option<SystemTime>,
    /// The notice comes when the time to gather is over.
    is_due: bool,
}

/// The links that went somewhere lately.
#[derive(Debug, Default)]
pub struct Trace {
    /// The newest first.
    recent: Vec<Went>,
    opened: Heap,
    problems: Heap,
    last: u64,
}

impl Trace {
    fn heap(&mut self, kind: Kind) -> &mut Heap {
        match kind {
            Kind::Opened => &mut self.opened,
            Kind::Problem => &mut self.problems,
        }
    }

    pub fn opened(&mut self, opened: Opened, settings: &Settings, now: SystemTime) {
        self.last += 1;
        self.add(Went::opened(self.last, opened), settings, now);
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
        let heap = self.heap(went.kind());
        // The clock can go back, and then nobody knows how long it was.
        let since = heap.last.and_then(|last| now.duration_since(last).ok());
        if !heap.is_due && since.is_none_or(|since| since > MOMENT) {
            heap.links.clear();
        }
        heap.links.push(went);
        heap.last = Some(now);
        heap.is_due = true;
    }

    /// Whether [`GATHER`] has to be waited for.
    pub fn is_due(&self) -> bool {
        self.opened.is_due || self.problems.is_due
    }

    /// The time to gather is over. Returns the notices that are to be shown.
    pub fn gathered(&mut self, now: SystemTime) -> Vec<Kind> {
        let mut kinds = Kind::ALL.to_vec();
        kinds.retain(|kind| {
            let heap = self.heap(*kind);
            if heap.is_due {
                heap.last = Some(now);
            }
            std::mem::take(&mut heap.is_due)
        });
        kinds
    }

    /// The links of the last notice of this kind.
    pub fn told(&self, kind: Kind) -> &[Went] {
        match kind {
            Kind::Opened => &self.opened.links,
            Kind::Problem => &self.problems.links,
        }
    }

    /// The user has answered the notice, so the next link starts a new one.
    pub fn answered(&mut self, kind: Kind) -> Vec<Went> {
        std::mem::take(self.heap(kind)).links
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
            problem: problem.map(str::to_owned),
        }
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
        assert_eq!(trace.gathered(at(1000)), [Kind::Opened]);
        assert_eq!(trace.told(Kind::Opened).len(), 2);
        assert!(!trace.is_due());
        assert_eq!(trace.gathered(at(1000)), []);

        // Soon after, so the same notice comes again and has all three.
        trace.opened(link(3), &settings, at(3900));
        assert_eq!(trace.gathered(at(4900)), [Kind::Opened]);
        assert_eq!(trace.told(Kind::Opened).len(), 3);

        trace.opened(link(4), &settings, at(8000));
        assert_eq!(trace.gathered(at(9000)), [Kind::Opened]);
        assert_eq!(trace.told(Kind::Opened).len(), 1);

        // The user has answered, or the clock went back.
        assert_eq!(trace.answered(Kind::Opened).len(), 1);
        trace.opened(link(5), &settings, at(9100));
        assert_eq!(trace.told(Kind::Opened).len(), 1);
        trace.gathered(at(10_100));
        trace.opened(link(6), &settings, at(5000));
        assert_eq!(trace.told(Kind::Opened).len(), 1);
    }

    #[test]
    fn a_problem_has_a_notice_of_its_own() {
        let settings = settings(Level::Rules);
        let mut trace = Trace::default();
        trace.opened(
            opened("https://a.example/", by("work"), None),
            &settings,
            at(0),
        );
        trace.opened(
            opened("https://b.example/", by("work"), Some("gone")),
            &settings,
            at(0),
        );
        let link = Link::parse("https://c.example/").unwrap();
        let lost = Lost {
            arrived: link.clone(),
            link,
            source: Source::Unknown("nobody said".to_owned()),
            by: Reason::Primary,
            error: "no browser is installed".to_owned(),
        };
        trace.lost(lost, &settings, at(0));
        assert_eq!(trace.gathered(at(1000)), [Kind::Problem, Kind::Opened]);
        assert_eq!(trace.told(Kind::Opened).len(), 1);
        let places: Vec<_> = trace
            .told(Kind::Problem)
            .iter()
            .map(|link| link.place.as_deref())
            .collect();
        assert_eq!(places, [Some("Firefox"), None]);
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
        let hosts: Vec<String> = trace
            .recent()
            .iter()
            .map(|link| link.address(false))
            .collect();
        assert_eq!(
            hosts,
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
