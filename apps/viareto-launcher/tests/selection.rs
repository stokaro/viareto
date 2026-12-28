//! The test executable stands in for both shells. A second process,
//! changed argument, lost token or second attempt is observable here.

#[cfg(target_os = "linux")]
mod on {
    use std::env;
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::io::{self, Write as _};
    use std::os::unix::ffi::OsStringExt as _;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::process::{Command, ExitCode, Stdio};

    const GTK: &str = "viareto-gtk";
    const PLASMA: &str = "viareto-plasma";
    const TOKEN: &str = "activation-example";

    fn record(shell: &OsStr, id: u32, token: &OsStr, args: &[OsString]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for word in [shell, OsStr::new(&id.to_string()), token]
            .into_iter()
            .chain(args.iter().map(OsString::as_os_str))
        {
            bytes.extend_from_slice(word.as_encoded_bytes());
            bytes.push(0);
        }
        bytes
    }

    fn send(app: &Path, desktop: &str, choice: &str, args: &[OsString], expected: Option<&str>) {
        let child = Command::new(app)
            .current_dir(app.parent().unwrap().parent().unwrap())
            .env_clear()
            .env("LANG", "en_US.UTF-8")
            .env("PATH", ".")
            .env("XDG_CURRENT_DESKTOP", desktop)
            .env("VIARETO_SHELL", choice)
            .env("XDG_ACTIVATION_TOKEN", TOKEN)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let id = child.id();
        let output = child.wait_with_output().unwrap();
        if let Some(name) = expected {
            assert_eq!(output.status.code(), Some(23), "{output:?}");
            assert_eq!(
                output.stdout,
                record(OsStr::new(name), id, OsStr::new(TOKEN), args)
            );
            assert!(output.stderr.is_empty(), "{output:?}");
        } else {
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(output.stdout.is_empty());
            let diagnostic = String::from_utf8(output.stderr).unwrap();
            assert!(
                diagnostic.contains("GTK") && diagnostic.contains("Plasma"),
                "{diagnostic}"
            );
            assert!(!diagnostic.contains("example"));
        }
    }

    pub fn exercise() -> ExitCode {
        let test = env::current_exe().unwrap();
        let name = test.file_name().unwrap();
        if name == GTK || name == PLASMA {
            let args = env::args_os().skip(1).collect::<Vec<_>>();
            let token = env::var_os("XDG_ACTIVATION_TOKEN").unwrap();
            let bytes = record(name, std::process::id(), &token, &args);
            io::stdout().write_all(&bytes).unwrap();
            // The program took the request but failed. Never try the
            // other program in response to its exit code.
            return ExitCode::from(23);
        }

        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("Браузер 100% 'tests'");
        fs::create_dir(&bin).unwrap();
        let app = bin.join("viareto");
        let gtk = bin.join(GTK);
        let plasma = bin.join(PLASMA);
        fs::copy(env!("CARGO_BIN_EXE_viareto-launcher"), &app).unwrap();
        // Another program in the working directory and PATH should
        // never receive a request, even with no working installation.
        fs::copy(&test, temp.path().join(GTK)).unwrap();
        let args = [
            OsString::from("--open-link"),
            OsString::from("--resident"),
            OsString::from("https://user@example.test/a b?foo=%2F&x=\"'^\n$HOME"),
            OsString::from("https://links.example/страница"),
            OsString::from(""),
            OsString::from_vec(vec![b'-', 0xff, 0x80]),
            OsString::from(format!("https://links.example/{}", "x".repeat(2000))),
        ];
        send(&app, "GNOME", "../viareto-gtk", &args, None);
        symlink(&app, &plasma).unwrap();
        send(&app, "KDE", "", &args, None);
        fs::remove_file(&plasma).unwrap();
        fs::copy(&test, &gtk).unwrap();
        send(&app, "KDE", "", &args, Some(GTK));
        send(&app, "KDE", "plasma", &args, Some(GTK));
        fs::write(&plasma, b"not executable").unwrap();
        send(&app, "KDE", "", &args, Some(GTK));
        fs::copy(&test, &plasma).unwrap();
        send(&app, "KDE", "", &args, Some(PLASMA));
        send(&app, "local:KDE", "bad", &[], Some(PLASMA));
        send(&app, "GNOME", "", &args, Some(GTK));
        send(&app, "KDE", "gtk", &["--resident".into()], Some(GTK));
        send(
            &app,
            "GNOME",
            "plasma",
            &["--dbus-service".into()],
            Some(PLASMA),
        );
        fs::remove_file(&gtk).unwrap();
        send(&app, "", "", &args, Some(PLASMA));
        println!("test choose_a_shell_for_the_desktop ... ok");
        ExitCode::SUCCESS
    }
}

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "linux")]
    return on::exercise();
    #[cfg(not(target_os = "linux"))]
    std::process::ExitCode::SUCCESS
}
