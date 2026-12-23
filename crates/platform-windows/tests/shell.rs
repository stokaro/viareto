//! Runs the shell on the screen of this machine. WinUI can start once in a
//! process, so the cases share one run.

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    // Nobody wants windows on their screen because of a test.
    if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
        println!("skipped: set VIARETO_TEST_SCREEN to use the screen of this machine");
        return std::process::ExitCode::SUCCESS;
    }
    if let Some(code) = beside_the_files() {
        return code;
    }
    cases();
    std::process::ExitCode::SUCCESS
}

#[cfg(not(windows))]
fn main() {}

/// Windows looks for the files of WinUI beside the program, and Cargo puts a
/// test into a folder of its own. So the test runs again where the files are.
#[cfg(windows)]
fn beside_the_files() -> Option<std::process::ExitCode> {
    let own = std::env::current_exe().expect("a program has a path");
    let Some(folder) = option_env!("VIARETO_PROGRAMS") else {
        panic!("run cargo xtask windows-runtime before the build");
    };
    let there = std::path::Path::new(folder).join("viareto-shell-test.exe");
    if own.file_name() == there.file_name() {
        return None;
    }
    std::fs::copy(&own, &there).expect("the folder can be written to");
    let status = std::process::Command::new(&there)
        .args(std::env::args_os().skip(1))
        .status()
        .expect("the test starts");
    let code = u8::try_from(status.code().unwrap_or(1)).unwrap_or(1);
    Some(std::process::ExitCode::from(code))
}

#[cfg(windows)]
fn cases() {
    use std::cell::Cell;
    use std::rc::Rc;

    use viareto_platform_windows::{quit, run};
    use viareto_ui_model::Signal;

    let has_started = Rc::new(Cell::new(false));
    let result = run({
        let has_started = has_started.clone();
        move |signal| {
            if signal == Signal::Started {
                has_started.set(true);
                std::thread::spawn(quit);
            }
        }
    });
    result.expect("WinUI starts");
    assert!(has_started.get());
    println!("ok: WinUI starts, and another thread ends it");
}
