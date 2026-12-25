//! Whether a command that opens a link is what the user typed last in a
//! terminal.
//!
//! The command `open` has often ended when its link arrives, so the process
//! says nothing any more. The terminal still does. The system notes when a
//! program last read from it, and that is when the user last pressed a key. A
//! command that they typed starts right after that. An agent has started long
//! before the user types into it.

use std::fs;
use std::mem::MaybeUninit;
use std::os::macos::fs::MetadataExt as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// More steps than any real way from a terminal to a command in it has.
const STEPS: usize = 16;

/// How long a shell may need from the last key to the start of a command.
const STARTS: Duration = Duration::from_secs(1);

/// `sys/proc_info.h` names it so for a process without a terminal.
const NONE: u32 = u32::MAX;

/// The processes of one terminal, from `sys/proc_info.h`.
const OF_A_TERMINAL: u32 = 3;

/// What the system says about the process of any user. The program `login`,
/// which stands between a terminal and the shell, belongs to root.
const SHORT: i32 = 13;

/// `proc_bsdshortinfo` from `sys/proc_info.h`.
#[repr(C)]
struct Short {
    process: u32,
    parent: u32,
    group: u32,
    status: u32,
    name: [u8; 16],
    flags: u32,
    users: [u32; 6],
    reserved: u32,
}

/// Whether the user typed the command with this process, or one that has ended,
/// in a terminal of the app in front, and has typed nothing there since.
pub fn is_typed(process: i32, app: i32) -> bool {
    let terminal = match about(process) {
        Some(about) if about.e_tdev == NONE || about.e_tpgid != about.pbi_pgid => {
            return false;
        }
        Some(about) => Terminal::all().find(|terminal| terminal.device == about.e_tdev),
        None => Terminal::all().max_by_key(|terminal| terminal.read),
    };
    terminal.is_some_and(|terminal| terminal.is_waiting(app))
}

/// The process that started this one.
pub fn parent(process: i32) -> Option<i32> {
    let about: Short = ask(process, SHORT)?;
    i32::try_from(about.parent).ok()
}

struct Terminal {
    device: u32,
    /// When a program last read what the user typed.
    read: SystemTime,
}

impl Terminal {
    /// The terminals of this user.
    fn all() -> impl Iterator<Item = Terminal> {
        // SAFETY: the call has no argument and cannot fail.
        let user = unsafe { libc::getuid() };
        let files = fs::read_dir("/dev").into_iter().flatten().flatten();
        files
            .filter(|file| file.file_name().as_encoded_bytes().starts_with(b"ttys"))
            .filter_map(|file| file.metadata().ok())
            .filter(move |about| about.st_uid() == user)
            .filter_map(|about| {
                Some(Terminal {
                    device: u32::try_from(about.st_rdev()).ok()?,
                    read: about.accessed().ok()?,
                })
            })
    }

    /// Whether the last thing that the user typed was a command that still
    /// runs, or one that has ended.
    fn is_waiting(&self, app: i32) -> bool {
        let processes = self.processes();
        let known = processes.iter().filter_map(|it| Some((*it, about(*it)?)));
        let known: Vec<_> = known.collect();
        let Some((_, one)) = known.first() else {
            return false;
        };
        if !is_below(processes.iter().copied().min().unwrap_or_default(), app) {
            return false;
        }
        let front = known.iter().filter(|(_, it)| it.pbi_pgid == one.e_tpgid);
        // The command ends in this moment, and the shell does not know yet.
        let Some((first, about)) = front.min_by_key(|(_, it)| started(it)) else {
            return true;
        };
        is_shell(*first) || started(about) + STARTS >= self.read
    }

    fn processes(&self) -> Vec<i32> {
        let mut found = [0_i32; 256];
        let size = i32::try_from(size_of_val(&found)).expect("a small buffer");
        // SAFETY: the buffer is ours and has the size that the call gets.
        let filled = unsafe {
            let to = found.as_mut_ptr().cast();
            libc::proc_listpids(OF_A_TERMINAL, self.device, to, size)
        };
        let count = usize::try_from(filled).unwrap_or_default() / size_of::<i32>();
        let found = found.iter().take(count);
        found.copied().filter(|process| *process > 0).collect()
    }
}

/// Whether the terminal itself started the process, and no other command did.
/// Some terminals start `login`, which starts the shell. Others start the shell
/// right away, and what it starts is a command.
fn is_shell(process: i32) -> bool {
    // SAFETY: the call takes any number.
    let leader = unsafe { libc::getsid(process) };
    // Nobody but root learns more about `login`.
    leader == process || (parent(process) == Some(leader) && about(leader).is_none())
}

/// Whether this app started the process. `tmux` has a process of its own that
/// no app started, and nobody can tell which app shows it.
fn is_below(process: i32, app: i32) -> bool {
    let mut at = process;
    for _ in 0..STEPS {
        if at == app {
            return true;
        }
        match parent(at) {
            Some(above) if above > 1 => at = above,
            _ => return false,
        }
    }
    false
}

fn started(about: &libc::proc_bsdinfo) -> SystemTime {
    let seconds = Duration::from_secs(about.pbi_start_tvsec);
    UNIX_EPOCH + seconds + Duration::from_micros(about.pbi_start_tvusec)
}

/// What the system says about a process of this user.
fn about(process: i32) -> Option<libc::proc_bsdinfo> {
    ask(process, libc::PROC_PIDTBSDINFO)
}

/// `T` is the structure of the flavor, in plain numbers.
fn ask<T>(process: i32, flavor: i32) -> Option<T> {
    let mut about = MaybeUninit::<T>::uninit();
    let size = i32::try_from(size_of::<T>()).ok()?;
    let to = about.as_mut_ptr().cast();
    // SAFETY: the structure is ours and has the size that the call gets.
    let filled = unsafe { libc::proc_pidinfo(process, flavor, 0, to, size) } == size;
    // SAFETY: the call says that it filled the whole structure.
    filled.then(|| unsafe { about.assume_init() })
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader};
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn a_command_is_not_the_shell() {
        // It gives the shell a terminal, without `login`.
        let mut script = Command::new("/usr/bin/script")
            .args(["-q", "/dev/null", "/bin/sh", "-c"])
            .arg("echo $$; /bin/sleep 20 & echo $!; wait")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(script.stdout.take().unwrap()).lines();
        let numbers = lines.map_while(Result::ok).filter_map(|line| {
            let digits = line.chars().filter(char::is_ascii_digit);
            digits.collect::<String>().parse().ok()
        });
        let numbers: Vec<i32> = numbers.take(2).collect();
        let found: Vec<bool> = numbers.iter().map(|it| is_shell(*it)).collect();
        script.kill().unwrap();
        script.wait().unwrap();
        assert_eq!(found, [true, false], "{numbers:?}");
    }

    #[test]
    fn the_way_up_goes_through_every_process() {
        let own = i32::try_from(std::process::id()).unwrap();
        let above = i32::try_from(std::os::unix::process::parent_id()).unwrap();
        assert_eq!(parent(own), Some(above));
        assert!(is_below(own, above) && !is_below(above, own));
        // The first process of the system belongs to root.
        assert_eq!(parent(1), Some(0));
        assert_eq!(parent(-1), None);
        let since = started(&about(own).unwrap()).elapsed().unwrap();
        assert!(since < Duration::from_secs(600), "{since:?}");
        assert!(!is_typed(own, own));
    }
}
