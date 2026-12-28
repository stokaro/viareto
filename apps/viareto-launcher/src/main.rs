//! The public Linux command. On success the desktop program replaces it
//! before anyone reads a link, a setting or the activation token.

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    let error = viareto_system::start_linux_shell();
    // Only a broken installation reaches here.
    let languages = viareto_system::languages();
    viareto_core::text::speak(viareto_core::text::best(
        languages.iter().map(String::as_str),
    ));
    let reason = viareto_core::say!("start-linux-shell", error = error.to_string());
    eprintln!("{reason}");
    std::process::ExitCode::FAILURE
}

// Other platforms check the workspace but ship a single native program.
#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}
