//! The page with the self-check: what keeps links from arriving, and the way
//! to put it right.

use viareto_core::checks::{Check, Finding, Fix, Verdict};
use viareto_core::feature::Platform;
use viareto_core::ports::DataAccess;
use viareto_core::say;
use viareto_ui_model::{Button, Control, Key, Row, Section, Tone};

use super::registration::{self, Attempt};

pub const DIAGNOSTICS: &str = "diagnostics";
pub const CHECK_AGAIN: &str = "check-again";
pub const SEND_TEST_LINK: &str = "send-test-link";
/// The start of the keys of the buttons that put something right.
const FIX: &str = "fix";

#[derive(Debug, Default)]
enum Test {
    #[default]
    None,
    /// The link is on its way.
    Running,
    Done(Finding),
}

/// What the page knows.
#[derive(Debug, Default)]
pub struct Diagnostics {
    /// `None` before the first answer.
    findings: Option<Vec<Finding>>,
    test: Test,
    /// The last examination that began. The answer of an earlier one is old.
    number: usize,
    /// The user has asked for it, so a screen reader tells the result.
    is_awaited: bool,
}

impl Diagnostics {
    /// Begins an examination and returns its number.
    pub fn begin(&mut self) -> usize {
        self.number += 1;
        self.number
    }

    /// The user waits for the next answer.
    pub fn wait(&mut self) {
        self.is_awaited = true;
    }

    /// Takes an answer. Returns what a screen reader has to say.
    pub fn examined(&mut self, number: usize, findings: Vec<Finding>) -> Option<String> {
        if number != self.number {
            return None;
        }
        // Another default browser takes the meaning from the last test link.
        let default = findings
            .iter()
            .find(|finding| finding.check == Check::DefaultBrowser);
        let is_old = |test: &Finding| match default.map(|finding| finding.verdict) {
            Some(Verdict::Passed) => test.fix == Some(Fix::MakeDefault),
            Some(Verdict::Failed) => test.verdict == Verdict::Passed,
            _ => false,
        };
        if matches!(&self.test, Test::Done(test) if is_old(test)) {
            self.test = Test::None;
        }
        self.findings = Some(findings);
        std::mem::take(&mut self.is_awaited).then(|| self.summary())
    }

    /// Begins a test, unless one is on its way.
    pub fn begin_test(&mut self) -> bool {
        let is_free = !matches!(self.test, Test::Running);
        self.test = Test::Running;
        is_free
    }

    pub fn tested(&mut self, finding: Finding) -> String {
        let text = finding.text.clone();
        self.test = Test::Done(finding);
        text
    }

    /// What the button with this key puts right.
    pub fn fix(&self, key: &str) -> Option<Fix> {
        let test = match &self.test {
            Test::Done(finding) => Some(finding),
            Test::None | Test::Running => None,
        };
        let mut findings = self.findings.iter().flatten().chain(test);
        findings
            .find(|finding| fix_key(finding.check).as_str() == key)?
            .fix
    }

    fn problems(&self) -> impl Iterator<Item = &Finding> {
        let findings = self.findings.iter().flatten();
        findings.filter(|finding| finding.verdict == Verdict::Failed)
    }

    fn summary(&self) -> String {
        match (self.findings.is_some(), self.problems().count()) {
            (false, _) => say!("checks-looking"),
            (true, 0) => say!("checks-fine"),
            (true, count) => say!("checks-found", count = count),
        }
    }

    pub fn describe(&self, attempt: &Attempt, platform: Platform) -> Vec<Section> {
        let has_problem = self.problems().next().is_some();
        let summary = Row::new(
            "summary",
            self.summary(),
            super::shell::note(
                match (&self.findings, has_problem) {
                    (None, _) => Tone::Plain,
                    (Some(_), false) => Tone::Success,
                    (Some(_), true) => Tone::Warning,
                },
                say!("checks-text"),
                vec![Button::new(CHECK_AGAIN, say!("checks-again"))],
            ),
        )
        .words(&say!("checks-search"));
        let mut first = vec![summary];
        for finding in self.problems() {
            first.push(row(finding));
            if finding.check == Check::DefaultBrowser {
                second_step(&mut first, attempt, platform);
            }
        }
        let others: Vec<Row> = self
            .findings
            .iter()
            .flatten()
            .filter(|finding| finding.verdict != Verdict::Failed)
            .map(row)
            .collect();
        let mut sections = vec![Section::new(first), Section::new(vec![self.test_link()])];
        if !others.is_empty() {
            sections.push(Section::new(others).title(say!("checks-others")));
        }
        sections
    }

    fn test_link(&self) -> Row {
        let send = Button::new(SEND_TEST_LINK, say!("test-link"));
        let (tone, text, fix) = match &self.test {
            Test::None => (Tone::Secondary, say!("test-link-text"), None),
            Test::Running => (Tone::Secondary, say!("test-link-waits"), None),
            Test::Done(finding) => (tone(finding.verdict), finding.text.clone(), button(finding)),
        };
        Row::new(
            Check::TestLink.key(),
            Check::TestLink.name(),
            super::shell::note(
                tone,
                text.to_owned(),
                fix.into_iter().chain([send]).collect(),
            ),
        )
        .words(&say!("test-link-search"))
    }
}

/// The way to the default browser can take more than the button.
fn second_step(rows: &mut Vec<Row>, attempt: &Attempt, platform: Platform) {
    let Some(row) = rows.last_mut() else { return };
    match attempt {
        Attempt::None => {}
        Attempt::Failed(problem) => row.problem = Some(problem.clone()),
        Attempt::InSettings | Attempt::Command(_) => {
            if let Control::Note { text, .. } = &mut row.control {
                registration::explanation(attempt, platform).clone_into(text);
            }
        }
    }
    if let Attempt::Command(command) = attempt {
        let control = Control::Value {
            text: command.clone(),
            tone: Tone::Plain,
            code: true,
        };
        rows.push(
            Row::new("fix-command", say!("default-command"), control)
                .words(&say!("command-search")),
        );
    }
}

fn row(finding: &Finding) -> Row {
    let mut text = finding.text.clone();
    if finding.fix == Some(Fix::OpenPermissions(DataAccess::BrowserProfiles)) {
        text.push('\n');
        text.push_str(&say!("browsers-refused-how"));
    }
    let control = super::shell::note(
        tone(finding.verdict),
        text,
        button(finding).into_iter().collect(),
    );
    Row::new(
        Key::from("check").part(finding.check.key()),
        finding.check.name(),
        control,
    )
}

const fn tone(verdict: Verdict) -> Tone {
    match verdict {
        Verdict::Passed => Tone::Success,
        Verdict::Failed => Tone::Error,
        Verdict::NotApplicable => Tone::Secondary,
        Verdict::Unknown => Tone::Info,
    }
}

fn fix_key(check: Check) -> Key {
    Key::from(FIX).part(check.key())
}

fn button(finding: &Finding) -> Option<Button> {
    let label = match finding.fix? {
        Fix::MakeDefault => say!("default-make"),
        Fix::StartAtLogin => say!("fix-login"),
        Fix::OpenPermissions(DataAccess::BrowserProfiles) => say!("files-and-folders"),
        Fix::OpenPermissions(DataAccess::SlackWorkspaces) => say!("open-system-settings"),
        Fix::AllowMenus => say!("allow"),
        Fix::AllowTitles => say!("allow"),
        Fix::ChooseBrowser => say!("fix-browser"),
        Fix::ShowBrowsers => say!("fix-browsers"),
        Fix::ShowRules => say!("fix-rules"),
        Fix::ClipboardOptions => say!("fix-options"),
    };
    Some(Button::new(fix_key(finding.check), label))
}
