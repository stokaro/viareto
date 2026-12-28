//! Keys that work in every app, where the desktop assigns them.
//!
//! No program can take keys for itself on Wayland. It tells the desktop what
//! commands it has, the user chooses the keys in a dialog of the desktop, and
//! the desktop reports each press.
//! <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html>

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use viareto_core::ports::{Assigned, DesktopKeys, KeyNews, PortError};
use viareto_core::say;
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::{Message, Type};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::portal::{self, PLACE, PORTAL, Refusal, Results};

const INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";

/// The first version with a method that opens the dialog again.
const CAN_CHANGE: u32 = 2;

/// How long the desktop may take for what it does without the user.
const AT_ONCE: Duration = Duration::from_secs(10);

/// How long the user may take for the dialog.
const PATIENCE: Duration = Duration::from_secs(600);

/// Whether the desktop assigns the keys, and no program can take them.
pub fn desktop_assigns_keys() -> bool {
    super::clipboard::is_wayland()
}

/// The way to the desktop that assigns the keys. `tell` gets the news on a
/// thread of its own.
pub fn desktop_keys(
    tell: impl Fn(KeyNews) + Send + 'static,
) -> Result<Box<dyn DesktopKeys>, PortError> {
    let bus = Connection::session().map_err(|error| failed(&error))?;
    // The desktop keeps the keys under the name of the application. In a
    // sandbox it knows the name, and an older portal takes it from the way
    // the program was started.
    let name = ("com.stokaro.viareto", HashMap::<&str, Value<'_>>::new());
    let registry = Some("org.freedesktop.host.portal.Registry");
    let _ = bus.call_method(Some(PORTAL), PLACE, registry, "Register", &name);
    Ok(Box::new(Desk::over(bus, tell)?))
}

struct Desk {
    bus: Connection,
    version: u32,
    session: Mutex<Option<OwnedObjectPath>>,
}

type Described = Vec<(String, HashMap<String, OwnedValue>)>;

impl DesktopKeys for Desk {
    fn can_change(&self) -> bool {
        self.version >= CAN_CHANGE
    }

    fn assign(
        &self,
        commands: &[(String, String)],
        token: Option<&str>,
    ) -> Result<Option<Vec<Assigned>>, PortError> {
        let session = self.open()?;
        let known = knows(&self.list(&session), commands);
        let keys = self.bind(session, commands)?;
        // From Plasma 6.4 the dialog of KDE is only for commands that are new
        // to it. It knows them also after "Cancel".
        if known && keys.is_some() && self.can_change() {
            self.change(token)?;
        }
        Ok(keys)
    }

    fn recall(&self, commands: &[(String, String)]) -> Result<Option<Vec<Assigned>>, PortError> {
        let session = self.open()?;
        // KDE has the keys in every session. Before Plasma 6.4 it opens its
        // settings whenever a program asks for them. GNOME has nothing before
        // a program asks, and then it answers without a dialog.
        let described = self.list(&session);
        if knows(&described, commands) {
            self.keep(session);
            return Ok(Some(assigned(described)));
        }
        self.bind(session, commands)
    }

    fn change(&self, token: Option<&str>) -> Result<(), PortError> {
        let session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let session = session
            .as_ref()
            .ok_or_else(|| PortError::new(say!("linux-no-keys")))?;
        let token = token.map(|token| ("activation_token", Value::from(token)));
        let options: HashMap<_, _> = token.into_iter().collect();
        let arguments = (session, "", options);
        let method = "ConfigureShortcuts";
        self.bus
            .call_method(Some(PORTAL), PLACE, Some(INTERFACE), method, &arguments)
            .map(drop)
            .map_err(|error| failed(&error))
    }
}

impl Desk {
    fn open(&self) -> Result<OwnedObjectPath, PortError> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        // A session takes one answer, so every question has its own.
        let name = format!("viareto{}", COUNT.fetch_add(1, Ordering::Relaxed));
        let options = HashMap::from([("session_handle_token", Value::from(name))]);
        let results = self.ask("CreateSession", &(options,), AT_ONCE)?;
        let results = results.unwrap_or_default();
        results
            .get("session_handle")
            .and_then(|handle| <&str>::try_from(handle).ok())
            .and_then(|handle| OwnedObjectPath::try_from(handle).ok())
            .ok_or_else(|| PortError::new(say!("linux-no-session")))
    }

    /// What the desktop knows in this session. A desktop that does not say it
    /// knows nothing.
    fn list(&self, session: &OwnedObjectPath) -> Described {
        let options = HashMap::<&str, Value<'_>>::new();
        let results = self.ask("ListShortcuts", &(session, options), AT_ONCE);
        described(results.ok().flatten().unwrap_or_default())
    }

    fn bind(
        &self,
        session: OwnedObjectPath,
        commands: &[(String, String)],
    ) -> Result<Option<Vec<Assigned>>, PortError> {
        let commands: Vec<_> = commands
            .iter()
            .map(|(command, text)| {
                let about = HashMap::from([("description", Value::from(text.as_str()))]);
                (command.as_str(), about)
            })
            .collect();
        let options = HashMap::<&str, Value<'_>>::new();
        let arguments = (&session, commands, "", options);
        let results = self.ask("BindShortcuts", &arguments, PATIENCE);
        let Ok(Some(results)) = results else {
            self.end(&session);
            return results.map(|_| None);
        };
        self.keep(session);
        Ok(Some(assigned(described(results))))
    }

    fn over(bus: Connection, tell: impl Fn(KeyNews) + Send + 'static) -> Result<Desk, PortError> {
        let properties = Some("org.freedesktop.DBus.Properties");
        let question = (INTERFACE, "version");
        let version = bus
            .call_method(Some(PORTAL), PLACE, properties, "Get", &question)
            .and_then(|reply| reply.body().deserialize::<OwnedValue>())
            .ok()
            .and_then(|version| u32::try_from(version).ok())
            .ok_or_else(|| PortError::new(say!("linux-cannot-assign")))?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(INTERFACE)
            .map_err(|error| failed(&error))?
            .build();
        let signals =
            MessageIterator::for_match_rule(rule, &bus, None).map_err(|error| failed(&error))?;
        thread::spawn(move || {
            for news in signals.filter_map(|signal| read(&signal.ok()?)) {
                tell(news);
            }
        });
        Ok(Desk {
            bus,
            version,
            session: Mutex::default(),
        })
    }

    /// `None` when the user has closed the dialog.
    fn ask<A>(
        &self,
        method: &str,
        arguments: &A,
        patience: Duration,
    ) -> Result<Option<Results>, PortError>
    where
        A: serde::Serialize + zbus::zvariant::DynamicType,
    {
        match portal::ask(&self.bus, INTERFACE, method, arguments, patience) {
            Ok(results) => Ok(Some(results)),
            // GNOME says the second one for "Cancel".
            Err(Refusal::Denied | Refusal::Ended) => Ok(None),
            Err(refusal) => Err(PortError::new(refusal.to_string())),
        }
    }

    /// The keys of an earlier session stop working.
    fn keep(&self, session: OwnedObjectPath) {
        let mut kept = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(old) = kept.replace(session) {
            self.end(&old);
        }
    }

    fn end(&self, session: &OwnedObjectPath) {
        let interface = Some("org.freedesktop.portal.Session");
        // A session that is gone already is what this is for.
        let _ = self
            .bus
            .call_method(Some(PORTAL), session, interface, "Close", &());
    }
}

fn failed(error: &zbus::Error) -> PortError {
    PortError::new(viareto_core::say!(
        "linux-portal-error",
        why = error.to_string()
    ))
}

fn read(signal: &Message) -> Option<KeyNews> {
    let body = signal.body();
    match signal.header().member()?.as_str() {
        "Activated" => {
            type Pressed = (OwnedObjectPath, String, u64, HashMap<String, OwnedValue>);
            let (_, command, _, mut options): Pressed = body.deserialize().ok()?;
            let token = options.remove("activation_token");
            let token = token.and_then(|token| String::try_from(token).ok());
            Some(KeyNews::Pressed {
                command,
                token: token.filter(|token| !token.is_empty()),
            })
        }
        "ShortcutsChanged" => {
            let (_, described): (OwnedObjectPath, Described) = body.deserialize().ok()?;
            Some(KeyNews::Changed(assigned(described)))
        }
        _ => None,
    }
}

fn described(mut results: Results) -> Described {
    let list = results.remove("shortcuts");
    let list = list.and_then(|list| Described::try_from(list).ok());
    list.unwrap_or_default()
}

fn knows(described: &Described, commands: &[(String, String)]) -> bool {
    let mut commands = commands.iter();
    commands.all(|(command, _)| described.iter().any(|(known, _)| known == command))
}

/// The commands that have keys. A desktop leaves the others out, or says
/// nothing about their keys.
fn assigned(described: Described) -> Vec<Assigned> {
    let with_keys = described.into_iter().filter_map(|(command, mut about)| {
        let keys = String::try_from(about.remove("trigger_description")?).ok()?;
        let keys = readable(&keys);
        (!keys.is_empty()).then_some(Assigned { command, keys })
    });
    with_keys.collect()
}

/// GNOME writes "Press <Control><Alt>o", with the first word in the language
/// of the user, and the keys as in its settings. KDE writes the keys as a
/// person would.
fn readable(text: &str) -> String {
    let Some((_, keys)) = text.split_once('<') else {
        return text.trim().to_owned();
    };
    let mut parts: Vec<String> = keys
        .split(['<', '>'])
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "Control" | "Primary" => "Ctrl".to_owned(),
            other => other.to_owned(),
        })
        .collect();
    if let Some(key) = parts.last_mut()
        && key.chars().count() == 1
    {
        *key = key.to_uppercase();
    }
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use zbus::Guid;
    use zbus::blocking::connection::Builder;

    use super::*;

    const SESSION: &str = "/org/freedesktop/portal/desktop/session/1_2/viareto";
    const MOMENT: Duration = Duration::from_secs(5);

    /// A desktop whose user answers the dialog in one way.
    struct Portal {
        answer: u32,
        /// The keys that every session has from the start, as in KDE.
        known: Option<&'static str>,
        asked: Sender<String>,
    }

    impl Portal {
        async fn respond(bus: &zbus::Connection, answer: u32, results: Results) -> OwnedObjectPath {
            let request = "/org/freedesktop/portal/desktop/request/1_2/a";
            let interface = "org.freedesktop.portal.Request";
            bus.emit_signal(
                None::<&str>,
                request,
                interface,
                "Response",
                &(answer, results),
            )
            .await
            .unwrap();
            request.try_into().unwrap()
        }
    }

    fn own(value: impl Into<Value<'static>>) -> OwnedValue {
        value.into().try_into().unwrap()
    }

    fn answered(keys: &str) -> Described {
        let about = |keys: Option<&str>| {
            let text = ("description".to_owned(), own("A command"));
            let keys = keys.map(|keys| ("trigger_description".to_owned(), own(keys.to_owned())));
            [text].into_iter().chain(keys).collect()
        };
        vec![
            ("open".to_owned(), about(Some(keys))),
            ("menu".to_owned(), about(None)),
        ]
    }

    #[zbus::interface(name = "org.freedesktop.portal.GlobalShortcuts")]
    impl Portal {
        #[zbus(property, name = "version")]
        async fn version(&self) -> u32 {
            2
        }

        async fn create_session(
            &self,
            options: HashMap<String, OwnedValue>,
            #[zbus(connection)] bus: &zbus::Connection,
        ) -> OwnedObjectPath {
            assert!(options.contains_key("session_handle_token"));
            let session = ("session_handle".to_owned(), own(SESSION));
            Portal::respond(bus, 0, HashMap::from([session])).await
        }

        async fn list_shortcuts(
            &self,
            session: OwnedObjectPath,
            _options: HashMap<String, OwnedValue>,
            #[zbus(connection)] bus: &zbus::Connection,
        ) -> OwnedObjectPath {
            assert_eq!(session.as_str(), SESSION);
            let known = Value::from(self.known.map(answered).unwrap_or_default());
            let known = ("shortcuts".to_owned(), known.try_into().unwrap());
            Portal::respond(bus, 0, HashMap::from([known])).await
        }

        async fn bind_shortcuts(
            &self,
            session: OwnedObjectPath,
            shortcuts: Described,
            _parent: String,
            _options: HashMap<String, OwnedValue>,
            #[zbus(connection)] bus: &zbus::Connection,
        ) -> OwnedObjectPath {
            assert_eq!(session.as_str(), SESSION);
            for (command, mut about) in shortcuts {
                let text = String::try_from(about.remove("description").unwrap()).unwrap();
                let _ = self.asked.send(format!("{command}: {text}"));
            }
            let keys = Value::from(answered("Press <Control><Alt>o"));
            let keys = ("shortcuts".to_owned(), keys.try_into().unwrap());
            Portal::respond(bus, self.answer, HashMap::from([keys])).await
        }

        async fn configure_shortcuts(
            &self,
            session: OwnedObjectPath,
            _parent: String,
            options: HashMap<String, OwnedValue>,
            #[zbus(connection)] bus: &zbus::Connection,
        ) {
            let _ = self.asked.send(format!("again: {options:?}"));
            let token = HashMap::from([("activation_token", Value::from("a-token"))]);
            let pressed = (&session, "open", 7_u64, token);
            let place = "/org/freedesktop/portal/desktop";
            bus.emit_signal(None::<&str>, place, INTERFACE, "Activated", &pressed)
                .await
                .unwrap();
            let changed = (&session, answered("Meta+O"));
            bus.emit_signal(None::<&str>, place, INTERFACE, "ShortcutsChanged", &changed)
                .await
                .unwrap();
        }
    }

    struct Bench {
        keys: Desk,
        news: Receiver<KeyNews>,
        asked: Receiver<String>,
        _desktop: Connection,
    }

    fn bench(answer: u32, known: Option<&'static str>) -> Bench {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (sender, asked) = channel();
        let desktop = thread::spawn(move || {
            let portal = Portal {
                answer,
                known,
                asked: sender,
            };
            Builder::async_io_unix_stream(theirs)
                .server(Guid::generate())
                .unwrap()
                .p2p()
                .serve_at("/org/freedesktop/portal/desktop", portal)
                .unwrap()
                .build()
                .unwrap()
        });
        let bus = Builder::async_io_unix_stream(ours).p2p().build().unwrap();
        let desktop = desktop.join().unwrap();
        let (sender, news) = channel();
        let keys = Desk::over(bus, move |news| drop(sender.send(news))).unwrap();
        Bench {
            keys,
            news,
            asked,
            _desktop: desktop,
        }
    }

    fn commands() -> Vec<(String, String)> {
        vec![("open".to_owned(), "Open the copied link".to_owned())]
    }

    fn open(keys: &str) -> Vec<Assigned> {
        vec![Assigned {
            command: "open".to_owned(),
            keys: keys.to_owned(),
        }]
    }

    #[test]
    fn the_desktop_assigns_the_keys_and_tells_about_a_press() {
        let bench = bench(0, None);
        assert!(bench.keys.change(None).is_err(), "there is nothing yet");
        let keys = bench.keys.assign(&commands(), None);
        assert_eq!(keys, Ok(Some(open("Ctrl+Alt+O"))));
        assert_eq!(bench.asked.recv().unwrap(), "open: Open the copied link");
        assert!(bench.keys.can_change());
        bench.keys.change(Some("another-token")).unwrap();
        assert!(bench.asked.recv().unwrap().contains("another-token"));
        let pressed = KeyNews::Pressed {
            command: "open".to_owned(),
            token: Some("a-token".to_owned()),
        };
        assert_eq!(bench.news.recv_timeout(MOMENT), Ok(pressed));
        let changed = KeyNews::Changed(open("Meta+O"));
        assert_eq!(bench.news.recv_timeout(MOMENT), Ok(changed));
    }

    #[test]
    fn a_dialog_that_the_user_closes_assigns_nothing() {
        for answer in [1, 2] {
            let bench = bench(answer, None);
            assert_eq!(bench.keys.assign(&commands(), None), Ok(None));
            assert!(bench.keys.change(None).is_err());
        }
    }

    #[test]
    fn at_the_next_start_the_desktop_is_not_asked_for_what_it_says_by_itself() {
        let kde = bench(0, Some("Meta+O"));
        assert_eq!(kde.keys.recall(&commands()), Ok(Some(open("Meta+O"))));
        assert!(kde.asked.try_recv().is_err(), "that would open a dialog");
        kde.keys.change(None).unwrap();

        let gnome = bench(0, None);
        let keys = gnome.keys.recall(&commands());
        assert_eq!(keys, Ok(Some(open("Ctrl+Alt+O"))));
        assert_eq!(gnome.asked.recv().unwrap(), "open: Open the copied link");
    }

    #[test]
    fn a_desktop_that_knows_the_commands_opens_its_dialog_all_the_same() {
        let bench = bench(0, Some(""));
        let keys = bench.keys.assign(&commands(), Some("a-token"));
        assert_eq!(keys, Ok(Some(open("Ctrl+Alt+O"))));
        assert_eq!(bench.asked.recv().unwrap(), "open: Open the copied link");
        let again = bench.asked.recv().unwrap();
        assert!(again.starts_with("again") && again.contains("a-token"));
    }

    #[test]
    fn the_keys_read_as_a_person_writes_them() {
        for (text, wanted) in [
            ("Press <Control><Alt>o", "Ctrl+Alt+O"),
            ("Drücken Sie <Shift><Super>F5", "Shift+Super+F5"),
            ("Meta+Ctrl+O", "Meta+Ctrl+O"),
            ("", ""),
        ] {
            assert_eq!(readable(text), wanted);
        }
    }
}
