//! The share menu of KDE Plasma.
//!
//! KDE's library Purpose has a folder for each program that takes something
//! from the menu. It starts the program in that folder with the name of a
//! socket, and passes what the user shares through it: a line with the
//! length, then the data as CBOR. The program answers with lines of JSON.
//! <https://invent.kde.org/frameworks/purpose>

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use viareto_core::link::Link;
use viareto_core::ports::{PortError, STAY_SWITCH};

use super::registration::{NAME, ask_bus};

/// The app waits for nothing else, so it answers at once.
const PATIENCE: Duration = Duration::from_secs(5);
/// More than any app shares.
const LIMIT: u64 = 4 * 1024 * 1024;
/// The first number of KDE for an error that a program describes itself.
/// <https://api.kde.org/kjob.html>
const FAILED: i32 = 100;

/// What an app shares. It can have more, such as a title.
#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    urls: Vec<String>,
}

/// Links from the share menu. The app waits for an answer.
#[derive(Debug)]
pub struct Shared {
    app: UnixStream,
    pub links: Vec<String>,
}

impl Shared {
    /// Gets the links. `arguments` are those that KDE starts the program with.
    pub fn receive(arguments: &[String]) -> Result<Shared, PortError> {
        let mut after = arguments
            .iter()
            .skip_while(|argument| *argument != "--server");
        let server = after
            .nth(1)
            .ok_or_else(|| PortError::new(viareto_core::say!("linux-share-socket")))?;
        Shared::from_app(Path::new(server)).map_err(|error| {
            PortError::new(viareto_core::say!(
                "linux-share-error",
                error = error.to_string()
            ))
        })
    }

    fn from_app(server: &Path) -> io::Result<Shared> {
        let app = UnixStream::connect(server)?;
        app.set_read_timeout(Some(PATIENCE))?;
        app.set_write_timeout(Some(PATIENCE))?;
        let mut reader = BufReader::new(&app);
        let mut length = String::new();
        reader.by_ref().take(32).read_line(&mut length)?;
        let length: u64 = length
            .trim_end()
            .parse()
            .ok()
            .filter(|length| *length <= LIMIT)
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut data = Vec::new();
        reader.take(length).read_to_end(&mut data)?;
        let data: Data = ciborium::from_reader(data.as_slice())
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Shared {
            app,
            links: links(data.urls),
        })
    }

    /// Tells the app how it ended. It shows a problem to the user.
    pub fn answer(mut self, problem: Option<&str>) {
        let answer = match problem {
            Some(problem) => json!({ "error": FAILED, "errorText": problem }),
            None => json!({ "percent": 100, "output": {} }),
        };
        // An app that has gone needs no answer.
        let _ = writeln!(self.app, "{answer}");
    }
}

/// KDE's add-on for browsers puts the text that a page shares next to its
/// link. Without a link the text stays, so that the user learns what is wrong.
fn links(mut shared: Vec<String>) -> Vec<String> {
    let is_link =
        |text: &String| !text.contains(char::is_whitespace) && Link::from_argument(text).is_ok();
    if shared.iter().any(is_link) {
        shared.retain(is_link);
    }
    shared
}

/// Starts the application, which goes on when this program and the one that
/// started it have ended. The session bus does it, if it knows Viareto.
pub fn start_resident(program: &Path) -> Result<(), PortError> {
    if ask_bus("StartServiceByName", &[NAME, "0"]).is_some() {
        return Ok(());
    }
    Command::new(program)
        .arg(STAY_SWITCH)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
        .map_err(|error| PortError::new(crate::explain(program.display(), error)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;

    fn arguments(server: &Path) -> Vec<String> {
        [
            "--server",
            server.to_str().unwrap(),
            "--pluginType",
            "ShareUrl",
            "--pluginPath",
            "/usr/share/kpackage/Purpose/com.stokaro.viareto/contents/code/main.sh",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// Plays the app. Returns what the program answers.
    fn share(data: Vec<u8>, length: usize, problem: Option<&str>) -> (Option<Vec<String>>, String) {
        let folder = tempfile::tempdir().unwrap();
        let server = folder.path().join("randomname-1");
        let listener = UnixListener::bind(&server).unwrap();
        let app = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.write_all(format!("{length}\n").as_bytes()).unwrap();
            // The program hangs up on a length that is too much.
            let _ = stream.write_all(&data);
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let mut answer = String::new();
            let _ = stream.read_to_string(&mut answer);
            answer
        });
        let shared = Shared::receive(&arguments(&server)).ok();
        let links = shared.as_ref().map(|shared| shared.links.clone());
        if let Some(shared) = shared {
            shared.answer(problem);
        }
        (links, app.join().unwrap())
    }

    fn data(value: &serde_json::Value) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(value, &mut bytes).unwrap();
        bytes
    }

    #[test]
    fn the_links_of_an_app_arrive() {
        let links = ["https://a.example/?x=1&y=ü", "https://b.example/"];
        let bytes = data(&json!({ "title": "A page", "urls": links, "other": [1, null] }));
        let (got, answer) = share(bytes.clone(), bytes.len(), None);
        assert_eq!(got.unwrap(), links);
        assert_eq!(answer, "{\"output\":{},\"percent\":100}\n");
        let (_, answer) = share(bytes.clone(), bytes.len(), Some("no browser"));
        assert_eq!(answer, "{\"error\":100,\"errorText\":\"no browser\"}\n");
    }

    #[test]
    fn the_text_next_to_a_link_is_no_link() {
        let of = |shared: &[&str]| links(shared.iter().map(|text| (*text).to_owned()).collect());
        let link = "https://a.example/";
        assert_eq!(of(&[link, "Read this"]), [link]);
        assert_eq!(of(&[link, "Note: read this"]), [link]);
        assert_eq!(of(&["Read this"]), ["Read this"]);
        assert_eq!(of(&[]), [""; 0]);
    }

    #[test]
    fn half_of_the_data_is_an_error() {
        let bytes = data(&json!({ "urls": ["https://a.example/"] }));
        let length = bytes.len();
        let half = bytes[..length / 2].to_vec();
        assert_eq!(share(half, length, None).0, None);
        assert_eq!(share(bytes, usize::MAX, None).0, None);
        assert_eq!(share(data(&json!({})), 1, None).0, Some(Vec::new()));
    }

    #[test]
    fn a_start_by_hand_has_no_socket() {
        assert!(Shared::receive(&[]).is_err());
        assert!(Shared::receive(&["--server".to_owned()]).is_err());
        assert!(Shared::receive(&arguments(Path::new("/no/such/socket"))).is_err());
    }
}
