//! The display for a program that was started without one.
//!
//! The session bus starts a program with the variables that it knows, and not
//! every desktop tells it where the display is.

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::{env, fs};

const WAYLAND: &str = "WAYLAND_DISPLAY";
const X11: &str = "DISPLAY";

/// The variables that name the user's only display, if this program has others
/// or none. Empty with several displays, because nobody can tell which one the
/// user looks at.
pub fn only_display() -> Vec<(&'static str, String)> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
    let found = displays(Path::new(&runtime), Path::new("/tmp/.X11-unix"));
    let is_known = |(name, value): &(&str, String)| env::var(name).is_ok_and(|own| own == *value);
    if found.iter().all(is_known) {
        return Vec::new();
    }
    found
}

fn displays(runtime: &Path, x11: &Path) -> Vec<(&'static str, String)> {
    let compositors = answering(runtime, "wayland-");
    let servers = answering(x11, "X");
    if compositors.len() > 1 || compositors.is_empty() && servers.len() > 1 {
        return Vec::new();
    }
    let compositor = compositors
        .first()
        .map(|number| (WAYLAND, format!("wayland-{number}")));
    // Beside a compositor this is the server for programs without Wayland.
    let server = servers.first().filter(|_| servers.len() == 1);
    let server = server.map(|number| (X11, format!(":{number}")));
    compositor.into_iter().chain(server).collect()
}

/// The numbers of the sockets in a folder that somebody listens on. A socket
/// stays behind when its program crashes.
fn answering(folder: &Path, prefix: &str) -> Vec<u32> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut numbers: Vec<u32> = entries
        .filter_map(|entry| {
            let name = entry.file_name();
            let number = name.to_str()?.strip_prefix(prefix)?.parse().ok()?;
            UnixStream::connect(entry.path()).is_ok().then_some(number)
        })
        .collect();
    numbers.sort_unstable();
    numbers
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// Closes a socket. A program that another test starts at this moment has
    /// it for a while longer.
    fn close(listener: UnixListener, path: &Path) {
        drop(listener);
        for _ in 0..500 {
            if UnixStream::connect(path).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("somebody still listens on {}", path.display());
    }

    #[test]
    fn the_only_display_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        fs::create_dir(at("x")).unwrap();
        let found = || displays(folder.path(), &at("x"));
        assert_eq!(found(), []);

        // One that has crashed, and the file that locks another one.
        let crashed = UnixListener::bind(at("wayland-0")).unwrap();
        close(crashed, &at("wayland-0"));
        fs::write(at("wayland-1.lock"), "").unwrap();
        assert_eq!(found(), []);

        let _server = UnixListener::bind(at("x/X0")).unwrap();
        assert_eq!(found(), [(X11, ":0".to_owned())]);

        let _compositor = UnixListener::bind(at("wayland-1")).unwrap();
        let both = [(WAYLAND, "wayland-1".to_owned()), (X11, ":0".to_owned())];
        assert_eq!(found(), both);

        // The server of another user.
        let other = UnixListener::bind(at("x/X1")).unwrap();
        assert_eq!(found(), both[..1]);
        drop(other);
        fs::remove_file(at("x/X1")).unwrap();

        let _second = UnixListener::bind(at("wayland-2")).unwrap();
        assert_eq!(found(), []);
    }

    #[test]
    fn several_servers_are_no_answer() {
        let folder = tempfile::tempdir().unwrap();
        let _first = UnixListener::bind(folder.path().join("X0")).unwrap();
        let _second = UnixListener::bind(folder.path().join("X1")).unwrap();
        assert_eq!(displays(Path::new("/nowhere"), folder.path()), []);
    }
}
