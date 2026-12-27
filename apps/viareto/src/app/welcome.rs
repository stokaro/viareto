//! The window of the first start: what Viareto does, and the few things to
//! decide before it can.

use viareto_core::catalog::is_built;
use viareto_core::choice;
use viareto_core::feature::Platform;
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
    let note = |key: &str, label: &str, text: String| {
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
    let menu = match platform {
        _ if !has_tray => "the menu of the settings",
        Platform::Macos => "the icon in the menu bar",
        Platform::Windows => "the icon in the notification area",
        Platform::Linux => "the icon in the panel",
    };
    let extension = if is_built("integration.browser-extension", platform) {
        " The browser extension of Viareto does it from the page."
    } else {
        ""
    };
    let list = choice::all(settings, &seen.browsers);
    let mut choices = vec![
        options::primary(settings, &list, seen)
            .help("You can add rules for the links that belong somewhere else."),
    ];
    choices.extend(
        seen.at_login
            .map(|state| options::start_at_login(state, platform)),
    );
    let mut choices = [Section::new(choices)];
    managed::lock(&mut choices, settings);
    let [choices] = choices;
    let mut page = Page::new(
        "welcome",
        "Welcome",
        vec![
            Section::new(vec![note(
                "about",
                "Each link opens where it belongs",
                "You click a link in any app, and Viareto opens it in the browser, the profile or \
                 the app that your rules choose. It can also ask you each time."
                    .to_owned(),
            )]),
            Section::new(registration::rows(seen, attempt, platform)),
            choices,
            Section::new(rules::setups(seen)),
            Section::new(vec![note(
                "inside-browsers",
                "Links inside a browser stay there",
                format!(
                    "A browser opens the links on its own pages itself. To send one through \
                     Viareto, copy it and choose Open Copied Link from {menu}.{extension}"
                ),
            )]),
        ],
    );
    // Most computers have no other link router.
    page.sections.retain(|section| !section.rows.is_empty());
    let form = Form {
        title: "Welcome to Viareto".to_owned(),
        page: page.key.clone(),
        pages: vec![page],
        search: None,
        buttons: vec![Button::new(DONE, "Done").role(ButtonRole::Default)],
        reveal: None,
    };
    (
        Content::Form(form),
        failed.map(|text| options::failure(options::NOT_SAVED, text)),
    )
}
