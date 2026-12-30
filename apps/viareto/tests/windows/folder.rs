//! Exercise the native folder panel and reopen its selection on a fresh
//! launch. Only the disposable macOS package job drives this test.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs};

use viareto_core::feature::Platform;
use viareto_core::ports::{Record, Store as _};
use viareto_core::settings::SettingsFile;
use viareto_core::sync::{self, Start};
use viareto_core::target::Target;
use viareto_system::store::{FileStore, Shared};
use viareto_ui_model::{Action, Change, Event, SelectedPath, Signal};

use super::{Bench, SETTINGS};

/// Neither a path supplied by the test driver nor an in-memory selection
/// from the other window tests counts as the answer of the system panel.
fn choose(bench: &mut Bench, local: &Path, chosen: &Path) -> SelectedPath {
    bench.probe.finish_launching();
    // finishLaunching can return before the delegate gets its notification.
    // Pump the same event loop that will deliver the native panel's reply.
    let launch = Instant::now() + Duration::from_secs(5);
    while !bench
        .signals
        .borrow()
        .iter()
        .any(|s| matches!(s, Signal::Started))
    {
        assert!(Instant::now() < launch, "AppKit did not finish launching");
        bench.probe.work(Duration::from_millis(20));
    }
    eprintln!("AppKit delivered its launch notification.");
    bench.restart(|_| {});
    bench.probe.appear();
    bench.open();
    bench.page("advanced");
    bench.probe.start_next_folder_panel_at(chosen);
    bench.press("choose-folder");
    assert!(bench.probe.chooses_folders(SETTINGS));
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut showing = 0;
    loop {
        bench.probe.work(Duration::from_millis(250));
        if bench.probe.displays_directory(SETTINGS, chosen) {
            // The initial URL can be visible while AppKit is still
            // attaching the sheet. Keep processing events as it settles.
            showing += 1;
            if showing == 4 {
                break;
            }
        } else {
            showing = 0;
        }
        assert!(
            Instant::now() < deadline,
            "the panel did not show the test folder"
        );
    }
    denied(chosen);
    eprintln!("AppKit is showing the external folder. Its marker is still inaccessible.");
    fs::write(local.join("ready"), std::process::id().to_string()).unwrap();

    let until = Instant::now() + Duration::from_secs(40);
    while Instant::now() < until {
        bench.probe.work(Duration::from_millis(50));
        for signal in bench.signals.borrow_mut().drain(..) {
            if let Signal::Used(Event {
                surface: SETTINGS,
                action,
                ..
            }) = signal
            {
                match action {
                    Action::Used(key, Change::Files(mut paths)) if key.as_str() == "folder" => {
                        assert_eq!(paths.len(), 1);
                        return paths.pop().unwrap();
                    }
                    Action::Dismissed | Action::FocusLost => {
                        panic!("the panel closed without a selection")
                    }
                    _ => {}
                }
            }
        }
    }
    panic!(
        "no selection returned (folder still visible: {})",
        bench.probe.displays_directory(SETTINGS, chosen)
    );
}

fn denied(folder: &Path) {
    // The test driver created this marker. A missing file would not prove
    // that the sandbox denied the read.
    let error = fs::read(folder.join("marker")).expect_err("unexpected access");
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
}

fn reopen(store: &FileStore) {
    let report = sync::exchange(store, &Shared, SystemTime::now()).unwrap();
    assert!(report.trouble.is_none(), "could not use the saved folder");
}

pub(super) fn require_runner(arguments: &[String]) {
    if env::var("RUNNER_OS").as_deref() != Ok("macOS")
        || env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted")
        || env::var("VIARETO_TEST_SCREEN").as_deref() != Ok("1")
        || arguments.len() != 3
    {
        eprintln!("The panel trial requires an unused GitHub-hosted desktop.");
        std::process::exit(2);
    }
}

pub(super) fn trial(bench: &mut Bench, step: &str, name: &str) {
    let binary = env::current_exe().unwrap();
    assert!(binary.starts_with("/Applications"));
    assert!(binary.ends_with("FolderPanel.app/Contents/MacOS/FolderPanel"));
    let home = PathBuf::from(env::var_os("VIARETO_PANEL_HOME").unwrap());
    assert_eq!(home.parent(), Some(Path::new("/Users")));
    let suffix = name.strip_prefix("ViaretoExternal.").unwrap();
    assert!(suffix.len() == 8 && suffix.bytes().all(|c| c.is_ascii_alphanumeric()));
    let outside = home.join(name);
    let sibling = outside.join("Sibling");
    let chosen = outside.join("Chosen Folder");
    let local = home.join("Library/Containers/com.example.viareto.panel-test/Data/State");
    let store = FileStore::in_folder(&local);
    denied(&sibling);
    denied(&chosen);
    match step {
        "choose" => {
            fs::create_dir(&local).unwrap();
            let folder = choose(bench, &local, &chosen);
            assert_eq!(
                &*folder, &chosen,
                "the native panel returned another folder"
            );
            assert_eq!(fs::read(folder.join("marker")).unwrap(), b"chosen");
            eprintln!("AppKit returned the chosen folder and granted access to its marker.");
            sync::begin(
                &store,
                &Shared,
                &folder,
                Platform::Macos,
                Start::Create,
                SystemTime::now(),
            )
            .unwrap();
            assert!(sync::local(&store).unwrap().is_some());
            drop(folder);
            denied(&chosen);
            println!("The selection released access in the original process.");
        }
        "reopen" => {
            assert_eq!(sync::local(&store).unwrap().unwrap().folder.path, chosen);
            reopen(&store);
            denied(&chosen);
            let (mut file, note) = SettingsFile::open(store.clone());
            assert!(note.is_none());
            file.update(|settings| settings.primary = Some(Target::Prompt))
                .unwrap();
            reopen(&store);
            denied(&chosen);
            assert_eq!(file.settings().primary, Some(Target::Prompt));
        }
        "disconnect" => {
            assert_eq!(sync::local(&store).unwrap().unwrap().folder.path, chosen);
            sync::end(&store).unwrap();
            assert!(store.read(Record::Shared).unwrap().is_none());
        }
        "disconnected" => {
            assert!(sync::local(&store).unwrap().is_none());
            let (file, note) = SettingsFile::open(store);
            assert!(note.is_none());
            assert_eq!(file.settings().primary, Some(Target::Prompt));
        }
        _ => panic!("unknown panel test"),
    }
    denied(&sibling);
    println!("Passed external folder test: {step}");
}
