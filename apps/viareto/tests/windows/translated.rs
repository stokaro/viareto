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
    #[cfg(windows)]
    {
        let store = folder.join("store");
        std::fs::create_dir_all(&store).expect("a folder for the store preview");
        for tag in ["en", "ru"] {
            let frames =
                crate::app::tests::edition::frames(viareto_core::feature::Platform::Windows, tag);
            for (name, frame) in frames {
                let file = store.join(format!("{system}-{name}-{tag}-{look}.png"));
                Native.show(&frame);
                probe.wait(Duration::from_millis(450));
                if name == "browsers" {
                    probe.picture_of_browsers(checked_browsers(&frame), &file);
                } else {
                    probe.picture(frame.surface, &file);
                }
                println!("{}", file.display());
                probe::audit(&format!("store-{name}-{tag}"));
                Native.hide(frame.surface);
                probe.wait(Duration::from_millis(150));
            }
        }
        let shared = folder.join("share");
        std::fs::create_dir_all(&shared).expect("a folder for the share target");
        for tag in ["en", "ru"] {
            let (editor, log) = crate::app::tests::windows_share(tag);
            for (name, frame) in [("rule", editor), ("log", log)] {
                let file = shared.join(format!("{system}-{name}-{tag}-{look}.png"));
                Native.show(&frame);
                probe.wait(Duration::from_millis(450));
                probe.picture(frame.surface, &file);
                println!("{}", file.display());
                probe::audit(&format!("share-{name}-{tag}"));
                Native.hide(frame.surface);
                probe.wait(Duration::from_millis(150));
            }
        }
    }
    let folder = folder.join("translation");
    std::fs::create_dir_all(&folder).expect("a folder for the translations");
    for (name, frame) in super::translated() {
        let file = folder.join(format!("{system}-{name}-{look}.png"));
        Native.show(&frame);
        probe.wait(Duration::from_millis(450));
        if name.starts_with("profiles-") {
            Native.show(&super::show_profiles(&frame));
            probe.wait(Duration::from_millis(450));
            #[cfg(target_os = "linux")]
            for key in super::PROFILE_NOTICES {
                assert!(
                    probe.row_in_view(frame.surface, key),
                    "{name} cannot see {key}"
                );
            }
        }
        #[cfg(target_os = "linux")]
        {
            probe.shoot(frame.surface, &file);
            if let Some(text) = probe.missing_glyphs(frame.surface) {
                panic!("{name} missing glyphs in {text}");
            }
        }
        #[cfg(windows)]
        {
            probe.picture(frame.surface, &file);
            println!("{}", file.display());
            probe::audit(name);
        }
        if matches!(name, "general-long" | "general-rtl") {
            check_sides(probe, &frame);
        }
        Native.hide(frame.surface);
        probe.wait(Duration::from_millis(150));
    }
}

/// The order includes a third checked browser even though only the first
/// two are available to the free picker. Keep all three visible in the sample.
#[cfg(windows)]
fn checked_browsers(frame: &viareto_ui_model::Frame) -> [&str; 3] {
    use viareto_ui_model::{Content, Control};

    let Content::Form(form) = &frame.content else {
        panic!("the Browsers page")
    };
    let list = form
        .items(&"shown".into())
        .expect("the saved browser order");
    std::array::from_fn(|i| {
        let row = list.items[i]
            .rows
            .iter()
            .find(|row| matches!(row.control, Control::Switch(_)))
            .expect("a switch for the browser");
        assert!(row.enabled && matches!(row.control, Control::Switch(true)));
        row.key.as_str()
    })
}

/// Compare the visible label and the selected value on GTK. Its combo row
/// includes them both. WinUI exposes the combo box itself as a control.
fn check_sides(probe: &Probe, frame: &viareto_ui_model::Frame) {
    use viareto_ui_model::Content;

    let Content::Form(form) = &frame.content else {
        panic!("a form")
    };
    let rows = form
        .pages
        .iter()
        .find(|p| p.key == form.page)
        .unwrap()
        .sections
        .iter()
        .flat_map(|group| &group.rows);
    let row = rows
        .clone()
        .find(|row| row.key.as_str() == "language")
        .unwrap();
    let surface = frame.surface;
    #[cfg(target_os = "linux")]
    let (label, control) = {
        let mut selected = None;
        for field in rows {
            let viareto_ui_model::Control::Choice { options, chosen } = &field.control else {
                continue;
            };
            let value = options
                .iter()
                .find(|option| Some(&option.key) == chosen.as_ref())
                .unwrap();
            assert!(
                probe.full_text(surface, &value.label),
                "truncated choice: {}",
                value.label
            );
            if field.key == row.key {
                selected = Some(&value.label);
            }
        }
        let left = |text: &str| {
            probe
                .left_of_text(surface, text)
                .unwrap_or_else(|| panic!("there is no {text}"))
        };
        (
            left(&row.label),
            left(selected.expect("a choice of languages")),
        )
    };
    #[cfg(windows)]
    let (label, control) = (
        probe
            .bounds_of_text(surface, &row.label)
            .expect("a language label")[0],
        probe
            .bounds(surface, row.key.as_str())
            .expect("a language control")[0],
    );
    let correct = if frame.is_rtl {
        label > control
    } else {
        label < control
    };
    assert!(correct, "{} at {label}, choice at {control}", row.label);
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
