//! Compares script engines for <https://github.com/stokaro/viareto/issues/5>.
//!
//! Each case runs in a process of its own. An engine that hangs, breaks or
//! takes all the memory then fails its case and nothing else.

#[cfg(feature = "boa")]
mod boa;
mod cases;
mod host;
#[cfg(all(feature = "jsc", target_os = "macos"))]
mod jsc;
#[cfg(feature = "quickjs")]
mod quickjs;
mod standard;

use std::env;
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use cases::{CASES, Case, Expected};

/// What a script may take.
const DEADLINE: Duration = Duration::from_millis(250);
const MEMORY: usize = 64 << 20;
const STACK: usize = 512 << 10;
/// Longer than the deadline, for a build without optimization on a slow
/// machine. An engine that needs more does not stop.
const PATIENCE: Duration = Duration::from_secs(5);
/// What the process may have used at the end.
const PEAK: u64 = 256 << 20;

const INTERFACE: &str = include_str!("interface.js");

/// A script is the body of a function, so it may return early. It starts in
/// the first line, which keeps the lines of its errors right.
fn body(script: &str) -> String {
    format!("(function () {{ {script}\n}})()")
}

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub script: &'a str,
    pub link: &'a str,
    pub app: Option<(&'a str, &'a str)>,
    pub until: Instant,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Output {
    /// The link and the lines of the console, as JSON.
    Done(String),
    Threw(String),
    Stopped,
}

type Engine = fn(Input<'_>) -> Output;

const ENGINES: &[(&str, Engine)] = &[
    #[cfg(feature = "quickjs")]
    ("quickjs", quickjs::run),
    #[cfg(feature = "boa")]
    ("boa", boa::run),
    #[cfg(all(feature = "jsc", target_os = "macos"))]
    ("jsc", jsc::run),
];

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let engine = |name: &str| ENGINES.iter().find(|(own, _)| *own == name);
    match arguments[..] {
        ["check"] => {
            let all: Vec<bool> = ENGINES.iter().map(|(name, _)| check(name)).collect();
            if all[0] {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        ["time"] => {
            for (name, run) in ENGINES {
                time(name, *run);
            }
            ExitCode::SUCCESS
        }
        ["standard", folder] => {
            standard::compare(folder.as_ref(), ENGINES[0].1);
            ExitCode::SUCCESS
        }
        ["one", name, index] => {
            let Some((_, run)) = engine(name) else {
                return ExitCode::FAILURE;
            };
            let case = &CASES[index.parse::<usize>().unwrap_or_default()];
            let output = in_thread(*run, case);
            println!("{}", verdict(case, &output));
            println!("{}", peak().unwrap_or_default());
            ExitCode::SUCCESS
        }
        _ => {
            println!("check | time | standard FOLDER");
            ExitCode::FAILURE
        }
    }
}

fn input(case: &Case) -> Input<'_> {
    Input {
        script: case.script,
        link: case.link,
        app: case.app,
        until: Instant::now() + DEADLINE,
    }
}

/// Every engine gets the same stack, which is larger than the one it may use.
fn in_thread(run: Engine, case: &'static Case) -> Output {
    thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(move || run(input(case)))
        .expect("a thread starts")
        .join()
        .unwrap_or_else(|_| Output::Threw("the engine panicked".to_owned()))
}

fn verdict(case: &Case, output: &Output) -> String {
    let done = |json: &str| serde_json::from_str::<(String, Vec<String>)>(json).ok();
    let is_right = match (case.expected, output) {
        (Expected::Link(link), Output::Done(json)) => done(json).is_some_and(|(is, _)| is == link),
        (Expected::Console(link, lines), Output::Done(json)) => {
            done(json).is_some_and(|(is, console)| is == link && console == lines)
        }
        (Expected::Threw(part), Output::Threw(message)) => message.contains(part),
        (Expected::Stopped, Output::Stopped) => true,
        (Expected::Ended, output) => *output != Output::Threw("the engine panicked".to_owned()),
        _ => false,
    };
    let mut text = format!("{output:?}");
    if let Some((cut, _)) = text.char_indices().nth(200) {
        text.truncate(cut);
    }
    format!("{}\t{text}", if is_right { "ok" } else { "wrong" })
}

fn check(engine: &str) -> bool {
    println!("== {engine}");
    let (mut right, mut safe) = (0, true);
    for (index, case) in CASES.iter().enumerate() {
        let (result, took) = one(engine, index);
        match result {
            Ok(()) => right += 1,
            Err(why) => {
                safe &= !case.is_safety;
                println!("  {}: {why} ({} ms)", case.name, took.as_millis());
            }
        }
    }
    let safe = if safe { "" } else { ", not safe" };
    println!("  {right} of {}{safe}", CASES.len());
    right == CASES.len()
}

fn one(engine: &str, index: usize) -> (Result<(), String>, Duration) {
    let start = Instant::now();
    let program = env::current_exe().expect("this program has a path");
    let mut child = Command::new(program)
        .args(["one", engine, &index.to_string()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the case starts");
    let is_over = loop {
        if child.try_wait().ok().flatten().is_some() {
            break true;
        }
        if start.elapsed() > PATIENCE {
            let _ = child.kill();
            break false;
        }
        thread::sleep(Duration::from_millis(1));
    };
    let took = start.elapsed();
    let output = child.wait_with_output().expect("the case ends");
    if !is_over {
        return (Err("was not interrupted".to_owned()), took);
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut lines = text.lines();
    let (Some(verdict), Some(peak)) = (lines.next(), lines.next()) else {
        return (Err(format!("broke the process: {}", output.status)), took);
    };
    let peak: u64 = peak.parse().unwrap_or_default();
    let result = match verdict.split_once('\t') {
        Some(("ok", _)) if peak > PEAK => Err(format!("used {} MB", peak >> 20)),
        Some(("ok", _)) => Ok(()),
        Some((_, output)) => Err(output.to_owned()),
        None => Err(verdict.to_owned()),
    };
    (result, took)
}

/// The most memory this process had. Windows is not measured.
#[cfg(unix)]
fn peak() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: the pointer is valid, and the call fills the structure.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 {
            return None;
        }
        usage.assume_init()
    };
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    Some(usage.ru_maxrss as u64 * unit)
}

#[cfg(not(unix))]
fn peak() -> Option<u64> {
    None
}

/// A whole run: a new engine, the interface, a short script, the result.
fn time(name: &str, run: Engine) {
    let case = CASES
        .iter()
        .find(|case| case.name == "delete and set parameters")
        .expect("the case exists");
    let before = peak();
    // The deadline is not the subject here, and a first run can be slow.
    let input = || Input {
        until: Instant::now() + PATIENCE,
        ..input(case)
    };
    let mut times: Vec<Duration> = (0..501)
        .map(|_| {
            let start = Instant::now();
            assert!(matches!(run(input()), Output::Done(_)));
            start.elapsed()
        })
        .collect();
    let first = times.remove(0);
    let after = peak();
    times.sort();
    let memory = match (before, after) {
        (Some(before), Some(after)) => format!("{} KB more memory", (after - before) >> 10),
        _ => "memory not measured".to_owned(),
    };
    println!(
        "{name}: first {:.2} ms, median {:.2} ms, slowest {:.2} ms, {memory}",
        first.as_secs_f64() * 1e3,
        times[250].as_secs_f64() * 1e3,
        times[499].as_secs_f64() * 1e3,
    );
}
