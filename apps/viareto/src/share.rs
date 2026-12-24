//! The share menu of KDE Plasma. KDE starts this program for the links and
//! ends it with the app that shares, so it never becomes the application.

use std::process::ExitCode;

use viareto_core::request::Channel;
use viareto_system::handover::Sent;
use viareto_system::{Shared, start_resident};

use crate::{click, program, report, start};

/// Hands the links over, as a click does it. The app that shares shows what
/// went wrong.
pub fn share(arguments: &[String]) -> ExitCode {
    let shared = match Shared::receive(arguments) {
        Ok(shared) => shared,
        Err(error) => {
            report(&[error.to_string()]);
            return ExitCode::FAILURE;
        }
    };
    let mut click = click::seen(&shared.links);
    click.channel = Channel::Share;
    let mut messages = Vec::new();
    let mut sent = click::hand_over(&click);
    if sent == Sent::NoResident && start::has_display() {
        match start_resident(program()) {
            Ok(()) => sent = start::hand_over_soon(&click),
            Err(error) => messages.push(error.to_string()),
        }
    }
    let outcome = click::settle(&click, sent);
    messages.extend(outcome.messages);
    report(&messages);
    shared.answer(
        (!outcome.is_complete)
            .then(|| messages.join("\n"))
            .as_deref(),
    );
    // KDE takes the answer only from a program that ends well.
    ExitCode::SUCCESS
}
