//! `doctor`: what keeps links from arriving here, and what this build can do.

use serde_json::{Value, json};
use viareto_core::checks::{self, Finding, Fix, Patient, Verdict};
use viareto_core::feature::{self, Platform};
use viareto_core::ports::WindowTitles as _;
use viareto_core::report::Report;
use viareto_core::settings::{self, Settings};
use viareto_core::{PRODUCT_NAME, VERSION, catalog};
use viareto_system::{Hosts, LoginItem, Registrar, Surroundings, System};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, default_browser, pretty};

pub fn examine(arguments: &Parsed) -> Outcome {
    let findings = match viareto_system::host() {
        Some(platform) => look(platform, arguments.has("--test-link"))?,
        None => Vec::new(),
    };
    let output = if arguments.has("--json") {
        pretty(&document(&findings))
    } else {
        text(&findings)
    };
    let is_failed = |finding: &&Finding| finding.verdict == Verdict::Failed;
    match findings.iter().filter(is_failed).count() {
        0 => Ok(output),
        count => Err(Failure::Incomplete {
            output,
            why: match count {
                1 => "one check failed".to_owned(),
                _ => format!("{count} checks failed"),
            },
        }),
    }
}

fn look(platform: Platform, sends_link: bool) -> Result<Vec<Finding>, Failure> {
    with_patient(platform, |patient, system, surroundings| {
        let mut findings = checks::examine(patient);
        if sends_link {
            findings.push(checks::send_test_link(patient, system, surroundings));
        }
        findings
    })
}

/// Does something with everything that Viareto asks the system.
fn with_patient<T>(
    platform: Platform,
    work: impl FnOnce(Patient<'_>, &System, &Surroundings) -> T,
) -> Result<T, Failure> {
    let program = default_browser::program()?;
    let store = configuration::store()?;
    // What is wrong with the file is a finding of its own.
    let settings =
        settings::load(&store).map_or_else(|_| Settings::default(), |(loaded, _)| loaded.settings);
    let surroundings = Surroundings::standard();
    let system = System::default();
    let patient = Patient {
        settings: &settings,
        store: &store,
        catalog: &system,
        registration: &Registrar::new(program.clone()),
        page_hosts: &Hosts::new(&program),
        startup: &LoginItem::new(program.clone()),
        sources: &system,
        keys: &system,
        // On macOS the answer would be about the terminal.
        titles: (platform != Platform::Macos).then(|| system.access()),
        clipboard: &system,
        surroundings: &surroundings,
        platform,
    };
    Ok(work(patient, &system, &surroundings))
}

/// `report`: what somebody who helps has to know about this computer.
pub fn report(arguments: &Parsed) -> Outcome {
    let platform = viareto_system::host()
        .ok_or_else(|| Failure::Failed("this system is not supported".to_owned()))?;
    let report = with_patient(platform, |patient, _, _| Report::about(patient))?;
    if arguments.has("--json") && arguments.value("--to").is_none() {
        let mut document = json!(report);
        document["schema_version"] = json!(SCHEMA_VERSION);
        return Ok(pretty(&document));
    }
    configuration::print_or_write(arguments, report.text().into_bytes(), "The report is")
}

const fn result(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Passed => "passed",
        Verdict::Failed => "FAILED",
        Verdict::NotApplicable => "not applicable",
        Verdict::Unknown => "unknown",
    }
}

fn document(findings: &[Finding]) -> Value {
    let host = viareto_system::host();
    let totals = host.map(|host| feature::totals(catalog::FEATURES, host));
    let fix = |fix: Fix| {
        host.map(|host| {
            json!({
                "id": fix.key(),
                "advice": fix.advice(host),
                "command": fix.command(host),
            })
        })
    };
    let check = |finding: &Finding| {
        json!({
            "id": finding.check.key(),
            "name": finding.check.name(),
            "result": finding.verdict,
            "text": finding.text,
            "fix": finding.fix.and_then(fix),
        })
    };
    json!({
        "schema_version": SCHEMA_VERSION,
        "product": PRODUCT_NAME,
        "version": VERSION,
        "platform": host.map(Platform::key),
        "checks": findings.iter().map(check).collect::<Vec<_>>(),
        "features": totals.map(|totals| json!({
            "implemented": totals.implemented,
            "planned": totals.planned,
            "unavailable": totals.unavailable,
        })),
    })
}

fn text(findings: &[Finding]) -> String {
    let Some(host) = viareto_system::host() else {
        return format!("{PRODUCT_NAME} {VERSION} on a system without desktop support");
    };
    let totals = feature::totals(catalog::FEATURES, host);
    let mut lines = vec![
        format!(
            "{PRODUCT_NAME} {VERSION} on {}\n{} features built, {} planned, {} not available on this platform",
            host.name(),
            totals.implemented,
            totals.planned,
            totals.unavailable
        ),
        String::new(),
    ];
    // What needs a hand comes first.
    let is_failed = |finding: &&Finding| finding.verdict == Verdict::Failed;
    let others = findings.iter().filter(|finding| !is_failed(finding));
    for finding in findings.iter().filter(is_failed).chain(others) {
        lines.push(format!(
            "{}: {}\n  {}",
            finding.check.name(),
            result(finding.verdict),
            finding.text
        ));
        if let Some(fix) = finding.fix {
            lines.push(format!("  {}", fix.advice(host)));
        }
    }
    lines.join("\n")
}
