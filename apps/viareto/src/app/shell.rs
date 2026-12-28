//! Words the shells show or read aloud, and the explanations they send back.

use viareto_core::say;
use viareto_ui_model::{Button, Control, ShellProblem, Tone};

/// The shell gives the sign a name for a screen reader when it adds meaning.
pub fn note(tone: Tone, text: String, buttons: Vec<Button>) -> Control {
    let spoken = match tone {
        Tone::Success => Some(say!("sign-success")),
        Tone::Warning => Some(say!("sign-warning")),
        Tone::Error => Some(say!("sign-error")),
        Tone::Plain | Tone::Secondary | Tone::Info => None,
    };
    Control::Note {
        tone,
        spoken,
        text,
        buttons,
    }
}

/// The shells report the reason, without choosing a language.
pub fn explain(problem: ShellProblem) -> String {
    match problem {
        ShellProblem::System(message) => message,
        ShellProblem::Handoff(error) => say!("shell-handoff", error = error),
        ShellProblem::Bus(error) => say!("shell-bus", error = error),
        ShellProblem::DefaultNeedsBundle => say!("shell-default-bundle"),
        ShellProblem::NoticesNeedBundle => say!("shell-notices-bundle"),
        ShellProblem::MacNoticesOff => say!("shell-notices-mac"),
        ShellProblem::WindowsNoticesOff => say!("shell-notices-windows"),
        ShellProblem::WindowsAllNoticesOff => say!("shell-all-notices-windows"),
        ShellProblem::NoticesByPolicy => say!("shell-notices-policy"),
        ShellProblem::NoWindowsNotices => say!("shell-no-notices-windows"),
        ShellProblem::NoDesktopNotices => say!("shell-no-notices-linux"),
    }
}
