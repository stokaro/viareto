//! The window of the first start: what Viareto does, and the few things to
//! decide before it can.

use viareto_core::catalog::is_built;
use viareto_core::choice;
use viareto_core::feature::Platform;
use viareto_core::say;
use viareto_core::settings::Settings;
use viareto_ui_model::{
    Button, ButtonRole, Content, Control, Dialog, Form, Page, Row, Section, Tone,
};

use super::managed;
use super::options;
use super::registration::{self, Attempt};
use super::rules;
use crate::work::Seen;

pub const DONE: &str = "done";

pub fn describe(
    settings: &Settings,
    seen: &Seen,
    attempt: &Attempt,
    failed: Option<&str>,
    platform: Platform,
    has_tray: bool,
) -> (Content, Option<Dialog>) {
    let note = |key: &str, label: String, text: String| {
        Row::new(
            key,
            label,
            Control::Note {
                tone: Tone::Plain,
                text,
                buttons: Vec::new(),
            },
        )
    };
    let mut inside = match platform {
        _ if !has_tray => say!("welcome-inside-no-icon"),
        Platform::Macos => say!("welcome-inside-macos"),
        Platform::Windows => say!("welcome-inside-windows"),
        Platform::Linux => say!("welcome-inside-linux"),
    };
    if is_built("integration.browser-extension", platform) {
        inside = [inside, say!("welcome-inside-extension")].join(" ");
    }
    let list = choice::all(settings, &seen.browsers);
    let mut choices =
        vec![options::primary(settings, &list, seen).help(say!("welcome-primary-help"))];
    choices.extend(
        seen.at_login
            .map(|state| options::start_at_login(state, platform)),
    );
    let mut choices = [Section::new(choices)];
    managed::lock(&mut choices, settings);
    let [choices] = choices;
    let mut page = Page::new(
        "welcome",
        say!("welcome-page"),
        vec![
            Section::new(vec![note(
                "about",
                say!("welcome-about"),
                say!("welcome-about-text"),
            )]),
            Section::new(registration::rows(seen, attempt, platform)),
            choices,
            Section::new(rules::setups(seen)),
            Section::new(vec![note(
                "inside-browsers",
                say!("welcome-inside"),
                inside,
            )]),
        ],
    );
    // Most computers have no other link router.
    page.sections.retain(|section| !section.rows.is_empty());
    let form = Form {
        title: say!("welcome-title"),
        page: page.key.clone(),
        pages: vec![page],
        search: None,
        buttons: vec![Button::new(DONE, say!("welcome-done")).role(ButtonRole::Default)],
        reveal: None,
    };
    (
        Content::Form(form),
        failed.map(|text| options::failure(options::NOT_SAVED, text)),
    )
}
