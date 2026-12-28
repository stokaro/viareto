//! The same application frames as on macOS. A separate process keeps the
//! settings window and its saved position out of the tests of the shell.

use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "linux")]
use viareto_platform_linux::{LinuxShell as Native, probe::Probe};
#[cfg(windows)]
use viareto_platform_windows::{WindowsShell as Native, probe, probe::Probe};
use viareto_ui_model::Shell as _;

fn pictures(probe: &Probe, folder: &Path, system: &str, look: &str) {
    let folder = folder.join("translation");
    std::fs::create_dir_all(&folder).expect("a folder for the translations");
    for (name, frame) in super::translated() {
        let file = folder.join(format!("{system}-{name}-{look}.png"));
        Native.show(&frame);
        probe.wait(Duration::from_millis(450));
        #[cfg(target_os = "linux")]
        probe.shoot(frame.surface, &file);
        #[cfg(windows)]
        {
            probe.picture(frame.surface, &file);
            println!("{}", file.display());
            probe::audit(name);
        }
        Native.hide(frame.surface);
        probe.wait(Duration::from_millis(150));
    }
}

#[cfg(target_os = "linux")]
pub fn take() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("pictures") {
        return;
    }
    assert!(std::env::var_os("VIARETO_TEST_SCREEN").is_some());
    let folder = args.next().expect("a folder");
    let system = args.next().expect("the desktop");
    let probe = Probe::start(|_| {}).expect("a display is there");
    for (dark, look) in [(false, "light"), (true, "dark")] {
        probe.dark(dark);
        pictures(&probe, Path::new(&folder), &system, look);
    }
}

#[cfg(windows)]
pub fn take() -> std::process::ExitCode {
    use viareto_ui_model::Signal;

    if std::env::args().nth(1).as_deref() != Some("pictures") {
        return std::process::ExitCode::SUCCESS;
    }
    probe::run_tests("viareto-translations-test.exe", |signals| {
        assert_eq!(
            signals.recv_timeout(Duration::from_secs(60)),
            Ok(Signal::Started)
        );
        let mut args = std::env::args().skip(2);
        let folder = args.next().expect("a folder");
        let look = args.next().expect("a theme");
        pictures(&Probe::new(), Path::new(&folder), "windows", &look);
        0
    })
}
