//! The feature ledger: what Viareto does on each platform, and how far it is.
//!
//! One record per behavior of the reference that a user can observe. A record says what the
//! reference application does and, for each platform, how Viareto provides
//! it and which issue owns the work. A platform that offers nothing to build
//! a feature on says so with the reason, so "planned", "built" and "not
//! possible here" stay apart.
//!
//! What Viareto does beyond the reference has a list of its own and does not
//! count for parity.
//!
//! The records are in [`crate::catalog`]. The command-line program prints
//! them, and `docs/parity.md` is the Markdown this module renders.

use std::fmt::Write as _;

/// A desktop platform Viareto supports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Macos,
    Windows,
    Linux,
}

impl Platform {
    /// The order of [`Feature::platforms`] and of the columns in documents.
    pub const ALL: [Platform; 3] = [Platform::Macos, Platform::Windows, Platform::Linux];

    /// The name in documents.
    pub const fn name(self) -> &'static str {
        match self {
            Platform::Macos => "macOS",
            Platform::Windows => "Windows",
            Platform::Linux => "Linux",
        }
    }

    /// The name in machine-readable output.
    pub const fn key(self) -> &'static str {
        match self {
            Platform::Macos => "macos",
            Platform::Windows => "windows",
            Platform::Linux => "linux",
        }
    }

    const fn index(self) -> usize {
        match self {
            Platform::Macos => 0,
            Platform::Windows => 1,
            Platform::Linux => 2,
        }
    }
}

/// How far a feature is on one platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Support {
    /// Not built yet.
    Planned {
        /// The platform mechanism it will use. Empty when the shared core
        /// does all of it.
        how: &'static str,
        /// The issue in stokaro/viareto that owns the work.
        issue: u32,
    },
    /// Built and verified on this platform.
    Implemented {
        /// The platform mechanism it uses.
        how: &'static str,
    },
    /// The platform offers nothing to build it on.
    Unavailable {
        /// The facility that is missing.
        why: &'static str,
    },
}

/// Planned on one platform, with the mechanism and the owning issue.
pub const fn planned(how: &'static str, issue: u32) -> Support {
    Support::Planned { how, issue }
}

/// Built on one platform, with the mechanism.
pub const fn built(how: &'static str) -> Support {
    Support::Implemented { how }
}

/// Not possible on one platform, with the missing facility.
pub const fn unavailable(why: &'static str) -> Support {
    Support::Unavailable { why }
}

/// Planned on every platform in the shared core, under one issue.
pub const fn shared(issue: u32) -> [Support; 3] {
    [planned("", issue); 3]
}

/// Planned on every platform under one issue, with each platform's mechanism.
pub const fn each(
    issue: u32,
    macos: &'static str,
    windows: &'static str,
    linux: &'static str,
) -> [Support; 3] {
    [
        planned(macos, issue),
        planned(windows, issue),
        planned(linux, issue),
    ]
}

/// The same support, with the work done on every platform.
#[must_use]
pub const fn everywhere([macos, windows, linux]: [Support; 3]) -> [Support; 3] {
    [
        built(macos.note()),
        built(windows.note()),
        built(linux.note()),
    ]
}

impl Support {
    /// The state in machine-readable output.
    pub const fn key(self) -> &'static str {
        match self {
            Support::Planned { .. } => "planned",
            Support::Implemented { .. } => "implemented",
            Support::Unavailable { .. } => "unavailable",
        }
    }

    /// The mechanism, or the reason the platform cannot provide the feature.
    pub const fn note(self) -> &'static str {
        match self {
            Support::Planned { how, .. } | Support::Implemented { how } => how,
            Support::Unavailable { why } => why,
        }
    }

    /// The owning issue of planned work.
    pub const fn issue(self) -> Option<u32> {
        match self {
            Support::Planned { issue, .. } => Some(issue),
            Support::Implemented { .. } | Support::Unavailable { .. } => None,
        }
    }

    fn cell(self) -> String {
        let state = match self {
            Support::Planned { issue, .. } => {
                format!("Planned ([#{issue}](https://github.com/stokaro/viareto/issues/{issue}))")
            }
            Support::Implemented { .. } => "Built".to_owned(),
            Support::Unavailable { .. } => "Not available".to_owned(),
        };
        let note = self.note();
        if note.is_empty() {
            state
        } else {
            format!("{state}: {}", escape_cell(note))
        }
    }
}

/// A part of the product. The ledger and `docs/parity.md` keep this order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Area {
    Routing,
    Picker,
    Browsers,
    Rules,
    Apps,
    Links,
    Clipboard,
    Tray,
    History,
    Integration,
    Automation,
    Settings,
    Distribution,
}

impl Area {
    pub const ALL: [Area; 13] = [
        Area::Routing,
        Area::Picker,
        Area::Browsers,
        Area::Rules,
        Area::Apps,
        Area::Links,
        Area::Clipboard,
        Area::Tray,
        Area::History,
        Area::Integration,
        Area::Automation,
        Area::Settings,
        Area::Distribution,
    ];

    /// The heading in documents.
    pub const fn title(self) -> &'static str {
        match self {
            Area::Routing => "Routing links",
            Area::Picker => "Browser picker",
            Area::Browsers => "Browsers, profiles and private windows",
            Area::Rules => "Rules",
            Area::Apps => "Links that open in desktop apps",
            Area::Links => "Link processing",
            Area::Clipboard => "Clipboard",
            Area::Tray => "Menu bar and tray",
            Area::History => "History and log",
            Area::Integration => "System integration",
            Area::Automation => "Automation",
            Area::Settings => "Settings",
            Area::Distribution => "Distribution and licensing",
        }
    }

    /// The name in machine-readable output, and the prefix of feature keys.
    pub const fn key(self) -> &'static str {
        match self {
            Area::Routing => "routing",
            Area::Picker => "picker",
            Area::Browsers => "browsers",
            Area::Rules => "rules",
            Area::Apps => "apps",
            Area::Links => "links",
            Area::Clipboard => "clipboard",
            Area::Tray => "tray",
            Area::History => "history",
            Area::Integration => "integration",
            Area::Automation => "automation",
            Area::Settings => "settings",
            Area::Distribution => "distribution",
        }
    }
}

/// One behavior a user can observe.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Feature {
    /// Stable key: the area's key, a dot and a name in kebab case.
    pub key: &'static str,
    pub area: Area,
    /// What the user gets, in a few words.
    pub title: &'static str,
    /// What the reference application does, as observed or documented. In the
    /// list of what goes beyond the reference, what Viareto does.
    pub reference: &'static str,
    /// The state on each platform, in the order of [`Platform::ALL`].
    pub platforms: [Support; 3],
}

impl Feature {
    pub const fn support(&self, platform: Platform) -> Support {
        self.platforms[platform.index()]
    }
}

/// How many features are in each state on a platform.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Totals {
    pub planned: usize,
    pub implemented: usize,
    pub unavailable: usize,
}

pub fn totals(features: &[Feature], platform: Platform) -> Totals {
    let mut totals = Totals::default();
    for feature in features {
        match feature.support(platform) {
            Support::Planned { .. } => totals.planned += 1,
            Support::Implemented { .. } => totals.implemented += 1,
            Support::Unavailable { .. } => totals.unavailable += 1,
        }
    }
    totals
}

/// Why a ledger is not acceptable, or `None` for a valid one.
///
/// A valid ledger has unique keys that start with their area's key, keeps the
/// areas in their order, names an issue for all planned work, and gives a
/// reason wherever a platform is left out.
pub fn problem(features: &[Feature]) -> Option<String> {
    let mut previous: Option<&Feature> = None;
    for (index, feature) in features.iter().enumerate() {
        let prefix = feature.area.key();
        let name = feature
            .key
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix('.'));
        let Some(name) = name else {
            return Some(format!(
                "{} does not start with its area, {prefix}.",
                feature.key
            ));
        };
        let kebab = !name.is_empty()
            && !name.starts_with('-')
            && !name.ends_with('-')
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !kebab {
            return Some(format!("{} is not in kebab case", feature.key));
        }
        if features[..index]
            .iter()
            .any(|other| other.key == feature.key)
        {
            return Some(format!("{} is listed twice", feature.key));
        }
        if previous.is_some_and(|previous| previous.area > feature.area) {
            return Some(format!("{} is out of the order of areas", feature.key));
        }
        if feature.title.is_empty() || feature.reference.is_empty() {
            return Some(format!("{} has no title or no reference", feature.key));
        }
        for platform in Platform::ALL {
            match feature.support(platform) {
                Support::Unavailable { why: "" } => {
                    return Some(format!(
                        "{} is unavailable on {} without a reason",
                        feature.key,
                        platform.name()
                    ));
                }
                Support::Planned { issue: 0, .. } => {
                    return Some(format!(
                        "{} is planned on {} and names no issue",
                        feature.key,
                        platform.name()
                    ));
                }
                _ => {}
            }
        }
        previous = Some(feature);
    }
    None
}

/// `docs/parity.md`, from the records and from those beyond the reference.
pub fn markdown(features: &[Feature], beyond: &[Feature]) -> String {
    let mut page = String::from(
        "# Feature parity\n\n\
         Generated from `crates/core/src/catalog.rs` by `cargo xtask parity-sync`. Do not edit it by hand.\n\n\
         Each row is one behavior of the [reference application](reference/velja.md). \"Planned\" links the \
         issue that owns the work and names the platform mechanism; a cell without a mechanism is done by \
         the shared core. \"Built\" means it works on that platform. \"Not available\" means the platform \
         offers nothing to build the feature on, with the reason. What Viareto does \
         [beyond the reference](#beyond-the-reference) stands at the end and is not in the totals.\n\n\
         The Linux column covers both [installed shells](decisions/linux-packages.md). They share the \
         link handler and the [interface model](interface.md). A desktop can limit what a shell can do. \
         The cells name those limits and where GTK and Plasma use different controls.\n\n",
    );
    page.push_str("| Platform | Built | Planned | Not available |\n| --- | ---: | ---: | ---: |\n");
    for platform in Platform::ALL {
        let totals = totals(features, platform);
        let _ = writeln!(
            page,
            "| {} | {} | {} | {} |",
            platform.name(),
            totals.implemented,
            totals.planned,
            totals.unavailable
        );
    }
    for area in Area::ALL {
        let rows = features.iter().filter(|feature| feature.area == area);
        table(&mut page, area.title(), "Reference behavior", rows);
    }
    table(&mut page, "Beyond the reference", "Behavior", beyond.iter());
    page
}

/// A part of the page. Without rows there is none.
fn table<'a>(
    page: &mut String,
    title: &str,
    behavior: &str,
    rows: impl Iterator<Item = &'a Feature>,
) {
    let mut rows = rows.peekable();
    if rows.peek().is_none() {
        return;
    }
    let _ = write!(
        page,
        "\n## {title}\n\n| Feature | {behavior} | macOS | Windows | Linux |\n| --- | --- | --- | --- | --- |\n",
    );
    for feature in rows {
        let _ = writeln!(
            page,
            "| {}<br>`{}` | {} | {} | {} | {} |",
            escape_cell(feature.title),
            feature.key,
            escape_cell(feature.reference),
            feature.support(Platform::Macos).cell(),
            feature.support(Platform::Windows).cell(),
            feature.support(Platform::Linux).cell(),
        );
    }
}

fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: Feature = Feature {
        key: "routing.sample",
        area: Area::Routing,
        title: "Sample",
        reference: "Does a | b",
        platforms: [
            built("Apple event"),
            planned("", 7),
            unavailable("No such service"),
        ],
    };

    #[test]
    fn a_valid_ledger_has_no_problem() {
        assert_eq!(problem(&[SAMPLE]), None);
    }

    #[test]
    fn a_key_outside_its_area_is_a_problem() {
        let feature = Feature {
            key: "rules.sample",
            ..SAMPLE
        };
        assert!(
            problem(&[feature])
                .unwrap()
                .contains("does not start with its area")
        );
    }

    #[test]
    fn a_key_that_is_not_kebab_case_is_a_problem() {
        for key in [
            "routing.",
            "routing.Sample",
            "routing.a_b",
            "routing.-a",
            "routing.a-",
        ] {
            let feature = Feature { key, ..SAMPLE };
            assert!(problem(&[feature]).unwrap().contains("kebab case"), "{key}");
        }
    }

    #[test]
    fn a_repeated_key_is_a_problem() {
        assert!(problem(&[SAMPLE, SAMPLE]).unwrap().contains("listed twice"));
    }

    #[test]
    fn areas_out_of_order_are_a_problem() {
        let later = Feature {
            key: "rules.sample",
            area: Area::Rules,
            ..SAMPLE
        };
        assert!(
            problem(&[later, SAMPLE])
                .unwrap()
                .contains("out of the order")
        );
    }

    #[test]
    fn a_platform_left_out_needs_a_reason() {
        let feature = Feature {
            platforms: [built(""), built(""), unavailable("")],
            ..SAMPLE
        };
        assert!(problem(&[feature]).unwrap().contains("without a reason"));
    }

    #[test]
    fn planned_work_needs_an_issue() {
        let feature = Feature {
            platforms: [built(""), planned("Registry", 0), built("")],
            ..SAMPLE
        };
        assert_eq!(
            problem(&[feature]).unwrap(),
            "routing.sample is planned on Windows and names no issue"
        );
    }

    #[test]
    fn the_helpers_plan_all_three_platforms() {
        assert_eq!(shared(9), [planned("", 9); 3]);
        assert_eq!(
            each(9, "a", "b", "c"),
            [planned("a", 9), planned("b", 9), planned("c", 9)]
        );
        assert_eq!(planned("a", 9).issue(), Some(9));
        assert_eq!(built("a").issue(), None);
    }

    #[test]
    fn totals_count_each_state() {
        assert_eq!(
            totals(&[SAMPLE], Platform::Macos),
            Totals {
                implemented: 1,
                ..Totals::default()
            }
        );
        assert_eq!(totals(&[SAMPLE], Platform::Windows).planned, 1);
        assert_eq!(totals(&[SAMPLE], Platform::Linux).unavailable, 1);
    }

    #[test]
    fn markdown_has_one_row_per_feature_and_escapes_bars() {
        let page = markdown(&[SAMPLE], &[]);
        assert!(page.contains("## Routing links"));
        assert!(page.contains(
            "| Sample<br>`routing.sample` | Does a \\| b | Built: Apple event | Planned ([#7](https://github.com/stokaro/viareto/issues/7)) | Not available: No such service |"
        ));
        assert!(!page.contains("## Rules"));
        assert!(page.contains("| macOS | 1 | 0 | 0 |"));
        assert!(!page.contains("## Beyond the reference"));
    }

    #[test]
    fn what_goes_beyond_the_reference_is_not_in_the_totals() {
        let own = Feature {
            key: "routing.own",
            title: "Own",
            ..SAMPLE
        };
        let page = markdown(&[SAMPLE], &[own]);
        assert!(page.contains("| macOS | 1 | 0 | 0 |"));
        let (_, beyond) = page.split_once("## Beyond the reference").unwrap();
        assert!(beyond.contains("| Own<br>`routing.own` |"));
    }
}
