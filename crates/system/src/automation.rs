//! Runs an automation of the user and waits for its end.
//!
//! The automation gets the path of a file about the link. The file is only
//! for the user, and it goes away when the automation has ended.

use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use tempfile::TempPath;
use viareto_core::automation::{Context, ContextFile};
use viareto_core::ports::PortError;
use viareto_core::say;

/// How often to look whether the program has ended.
const LOOK: Duration = Duration::from_millis(20);
/// How long a program gets to end by itself after it was asked to.
#[cfg(unix)]
const GRACE: Duration = Duration::from_secs(1);
/// More than any program says about one mistake.
const MOST_WORDS: u64 = 4096;

/// Runs the command that `prepare` makes for the path of the context file.
pub(crate) fn run(
    context: &Context,
    limit: Duration,
    prepare: impl FnOnce(&str) -> Result<Command, PortError>,
) -> Result<(), PortError> {
    let folder = std::env::temp_dir();
    let file = write(&folder, context)?;
    let path = file.to_str().ok_or_else(|| {
        PortError::new(say!("program-path", folder = folder.display().to_string()))
    })?;
    start(prepare(path)?, Stdio::null(), limit)
}

/// What a program prints, when it ends in time.
#[cfg(target_os = "macos")]
pub(crate) fn output(command: Command, limit: Duration) -> Result<Vec<u8>, PortError> {
    let failed = |error: std::io::Error| PortError::new(error.to_string());
    let mut output = tempfile::tempfile().map_err(failed)?;
    start(command, output.try_clone().map_err(failed)?.into(), limit)?;
    let mut text = Vec::new();
    output
        .seek(SeekFrom::Start(0))
        .and_then(|_| output.read_to_end(&mut text))
        .map_err(failed)?;
    Ok(text)
}

/// Starts a program and waits for its end.
fn start(mut command: Command, output: Stdio, limit: Duration) -> Result<(), PortError> {
    // A pipe would hold up a program that writes more than fits into it.
    let mut errors = tempfile::tempfile().ok();
    let own = errors.as_ref().and_then(|errors| errors.try_clone().ok());
    command
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(own.map_or_else(Stdio::null, Stdio::from));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // With a group of its own everything that it starts can end with it.
        command.process_group(0);
    }
    let name = Path::new(command.get_program()).display().to_string();
    let child = command
        .spawn()
        .map_err(|error| PortError::new(crate::explain(name, error)))?;
    wait(Family::new(child), limit).map_err(|why| {
        PortError::new(match errors.as_mut().and_then(said) {
            Some(words) => crate::explain(why, words),
            None => why,
        })
    })
}

/// Writes the file about the link. A program can read it as soon as this
/// returns.
fn write(folder: &Path, context: &Context) -> Result<TempPath, PortError> {
    let failed = |error: std::io::Error| {
        PortError::new(say!(
            "program-write",
            folder = folder.display().to_string(),
            error = error.to_string()
        ))
    };
    // Unix lets only the user read such a file, and on Windows the folder
    // belongs to the user.
    let mut file = tempfile::Builder::new()
        .prefix("viareto-")
        .suffix(".json")
        .tempfile_in(folder)
        .map_err(failed)?;
    let content = ContextFile::new(context.clone(), SystemTime::now()).content();
    file.write_all(&content).map_err(failed)?;
    Ok(file.into_temp_path())
}

fn wait(mut family: Family, limit: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        match family.child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(match status.code() {
                    Some(code) => say!("program-code", code = code.to_string()),
                    None => say!("program-status", status = status.to_string()),
                });
            }
            Ok(None) if started.elapsed() >= limit => {
                family.stop();
                return Err(say!("program-time", seconds = limit.as_secs()));
            }
            Ok(None) => std::thread::sleep(LOOK),
            Err(error) => {
                family.stop();
                return Err(error.to_string());
            }
        }
    }
}

/// The first line that the program wrote about its mistake.
fn said(errors: &mut File) -> Option<String> {
    let mut text = Vec::new();
    errors.seek(SeekFrom::Start(0)).ok()?;
    errors.take(MOST_WORDS).read_to_end(&mut text).ok()?;
    let text = String::from_utf8_lossy(&text);
    // The message goes on after it, with a full stop of its own.
    let mut lines = text.lines().map(|line| line.trim().trim_end_matches('.'));
    lines.find(|line| !line.is_empty()).map(str::to_owned)
}

/// A program and everything that it starts.
struct Family {
    child: Child,
    #[cfg(windows)]
    job: Option<crate::windows::Job>,
}

impl Family {
    fn new(child: Child) -> Family {
        Family {
            #[cfg(windows)]
            job: crate::windows::Job::with(&child),
            child,
        }
    }

    #[cfg(unix)]
    fn stop(&mut self) {
        use rustix::process::{Pid, Signal, kill_process_group};
        let group = Pid::from_child(&self.child);
        let _ = kill_process_group(group, Signal::TERM);
        let asked = Instant::now();
        while asked.elapsed() < GRACE && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(LOOK);
        }
        let _ = kill_process_group(group, Signal::KILL);
        let _ = self.child.wait();
    }

    #[cfg(windows)]
    fn stop(&mut self) {
        if let Some(job) = &self.job {
            job.stop();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use viareto_core::link::Link;
    use viareto_core::request::Channel;

    use super::*;

    const LINK: &str = "https://example.com/$(touch%20x)?a=`id`&b=\";rm -rf ~;\"&calc&%PATH%";

    fn context() -> Context {
        let link = Link::parse(LINK).unwrap();
        Context {
            arrived: link.clone(),
            link,
            channel: Channel::Click,
            source: None,
            keys: None,
            rule: None,
            background: false,
        }
    }

    #[cfg(unix)]
    mod unix {
        use std::os::unix::fs::PermissionsExt as _;

        use super::*;

        /// Runs a script with the path of the file as `$1`.
        fn script(text: &str, limit: Duration) -> (Result<(), PortError>, String) {
            let mut path = String::new();
            let result = run(&context(), limit, |file| {
                file.clone_into(&mut path);
                let mut command = Command::new("/bin/sh");
                command.args(["-c", text, "sh", file]);
                Ok(command)
            });
            (result, path)
        }

        #[test]
        fn the_program_reads_the_file_and_nobody_else_does() {
            let folder = tempfile::tempdir().unwrap();
            let copy = folder.path().join("copy.json");
            let text = format!("cp -p \"$1\" '{}'", copy.display());
            let (result, path) = script(&text, Duration::from_secs(20));
            assert_eq!(result, Ok(()));
            assert!(!Path::new(&path).exists(), "{path}");
            let mode = fs::metadata(&copy).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let read = ContextFile::read(&fs::read(&copy).unwrap()).unwrap();
            assert_eq!(read.context, context());
            assert!(read.opened > 1_700_000_000_000);
        }

        #[test]
        fn nothing_of_the_link_is_on_the_command_line() {
            let folder = tempfile::tempdir().unwrap();
            let seen = folder.path().join("seen");
            let text = format!("printf '%s\\n' \"$0\" \"$@\" > '{}'", seen.display());
            let (result, path) = script(&text, Duration::from_secs(20));
            assert_eq!(result, Ok(()));
            assert_eq!(fs::read_to_string(seen).unwrap(), format!("sh\n{path}\n"));
        }

        #[test]
        fn a_failure_says_how_it_ended() {
            let long = Duration::from_secs(20);
            let error = |text: &str| script(text, long).0.unwrap_err().to_string();
            assert_eq!(error("exit 3"), "it ended with exit code 3");
            assert_eq!(
                error("echo; echo 'No such list.' >&2; exit 1"),
                "it ended with exit code 1: No such list"
            );
            // More than fits into a pipe holds nobody up.
            assert_eq!(
                error("yes full | head -n 50000 >&2; exit 4"),
                "it ended with exit code 4: full"
            );
            assert!(error("kill -9 $$").starts_with("it ended early"));
            let missing = run(&context(), long, |_| Ok(Command::new("/no/such/program")));
            assert!(
                missing
                    .unwrap_err()
                    .to_string()
                    .contains("/no/such/program")
            );
        }

        #[test]
        #[cfg(target_os = "macos")]
        fn what_a_program_prints_comes_in_time_or_not_at_all() {
            let print = |text: &str, limit: Duration| {
                let mut command = Command::new("/bin/sh");
                command.args(["-c", text]);
                output(command, limit)
            };
            let names = print("printf 'a\\nb\\n'", Duration::from_secs(20)).unwrap();
            assert_eq!(names, b"a\nb\n");
            let error = print("echo a; sleep 600", Duration::from_secs(1)).unwrap_err();
            assert_eq!(error.to_string(), "it did not end within 1 seconds");
        }

        #[test]
        fn everything_ends_at_the_deadline() {
            let folder = tempfile::tempdir().unwrap();
            let child = folder.path().join("child");
            let text = format!("sleep 600 & echo $! > '{}'; wait", child.display());
            let started = Instant::now();
            let (result, path) = script(&text, Duration::from_secs(1));
            assert_eq!(
                result.unwrap_err().to_string(),
                "it did not end within 1 seconds"
            );
            assert!(started.elapsed() < Duration::from_secs(10));
            assert!(!Path::new(&path).exists());
            // What it started has ended too. A program without a parent goes away
            // a moment later.
            let child = fs::read_to_string(child).unwrap();
            let is_running = || {
                let state = Command::new("ps")
                    .args(["-o", "stat=", "-p", child.trim()])
                    .output()
                    .unwrap();
                let state = String::from_utf8(state.stdout).unwrap();
                !state.trim().is_empty() && !state.starts_with('Z')
            };
            while is_running() {
                assert!(started.elapsed() < Duration::from_secs(20), "it stays");
                std::thread::sleep(LOOK);
            }
        }
    }

    #[cfg(windows)]
    mod windows {
        use super::*;

        /// Runs the lines of a batch file with the path of the file as `%1`.
        fn script(folder: &Path, lines: &str, limit: Duration) -> (Result<(), PortError>, String) {
            let batch = folder.join("run it.cmd");
            fs::write(&batch, format!("@echo off\r\n{lines}\r\n")).unwrap();
            let mut path = String::new();
            let result = run(&context(), limit, |file| {
                file.clone_into(&mut path);
                let mut command = Command::new(&batch);
                command.arg(file).current_dir(folder);
                Ok(command)
            });
            (result, path)
        }

        #[test]
        fn a_batch_file_reads_the_context() {
            let folder = tempfile::tempdir().unwrap();
            let long = Duration::from_secs(30);
            let lines = "copy /y \"%~1\" copy.json >nul\r\n>seen.txt echo %*";
            let (result, path) = script(folder.path(), lines, long);
            assert_eq!(result, Ok(()));
            assert!(!Path::new(&path).exists(), "{path}");
            let copy = fs::read(folder.path().join("copy.json")).unwrap();
            assert_eq!(ContextFile::read(&copy).unwrap().context, context());
            let seen = fs::read_to_string(folder.path().join("seen.txt")).unwrap();
            assert_eq!(seen.trim().trim_matches('"'), path);

            let (result, _) = script(folder.path(), "exit /b 3", long);
            let error = result.unwrap_err().to_string();
            assert_eq!(error, "it ended with exit code 3");
        }

        #[test]
        fn everything_ends_at_the_deadline() {
            let folder = tempfile::tempdir().unwrap();
            let lines = "ping -n 600 127.0.0.1 >ping.txt";
            let (result, _) = script(folder.path(), lines, Duration::from_secs(2));
            assert_eq!(
                result.unwrap_err().to_string(),
                "it did not end within 2 seconds"
            );
            // Nobody can delete the file while the program below still runs.
            let started = Instant::now();
            while fs::remove_file(folder.path().join("ping.txt")).is_err() {
                assert!(started.elapsed() < Duration::from_secs(10), "it stays");
                std::thread::sleep(LOOK);
            }
        }
    }
}
