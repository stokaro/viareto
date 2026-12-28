//! The active window under KWin, and the apps that have windows.
//!
//! Wayland shows a program no windows but its own. KWin runs scripts that
//! know the active one, and it takes a script over the session bus, so
//! nothing has to be installed. A script that answers a question is gone after
//! that. The one that tells which window comes to the front stays until
//! Viareto ends.
//! <https://develop.kde.org/docs/plasma/kwin/api/>

use std::error::Error;
use std::io::Write as _;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;
use viareto_core::word;

use tempfile::NamedTempFile;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, connection};

const KWIN: &str = "org.kde.KWin";

/// KWin answers within a few milliseconds, and the user waits for the link.
const PATIENCE: Duration = Duration::from_millis(100);

/// For what no user waits for.
const LONG: Duration = Duration::from_secs(10);

/// The name of the script that stays.
const FRONT: &str = "viareto-front";

/// Where the script sends its answer.
struct Answer(Sender<Active>);

/// Where scripts send the identities of apps.
struct Apps(Sender<Vec<String>>);

#[zbus::interface(name = "com.stokaro.viareto.Windows")]
impl Apps {
    /// A script can send a list only as one of values of any type, so this is
    /// a text with a line for each app.
    fn are(&self, apps: String) {
        let apps = apps.lines().filter(|app| !app.is_empty());
        let _ = self.0.send(apps.map(str::to_owned).collect());
    }
}

/// The window that is active.
pub struct Active {
    /// The identity of its app.
    pub app: String,
    pub title: String,
}

#[zbus::interface(name = "com.stokaro.viareto.ActiveWindow")]
impl Answer {
    fn is(&self, app: String, title: String) {
        let _ = self.0.send(Active { app, title });
    }
}

/// The identity of the app whose window is active. `None` on another desktop.
pub fn active_app() -> Option<String> {
    let active = ask("\"\"").ok()?;
    Some(active.app).filter(|app| !app.is_empty())
}

/// The active window with its title, which nobody needs to know the app.
pub fn active_window() -> Option<Active> {
    ask("String(active.caption)").ok()
}

/// `title` is the part of the script that gives the title.
fn ask(title: &str) -> Result<Active, Box<dyn Error>> {
    let (sender, answers) = channel();
    let bus = connection::Builder::session()?
        .method_timeout(PATIENCE)
        .serve_at("/active", Answer(sender))?
        .build()?;
    let own = bus.unique_name().ok_or(word!("linux-bus-name"))?;
    let mut script = tempfile::Builder::new().suffix(".js").tempfile()?;
    // The window has another name in the scripts of Plasma 5.
    write!(
        script,
        "const active = workspace.activeWindow ?? workspace.activeClient;\n\
         callDBus(\"{own}\", \"/active\", \"com.stokaro.viareto.ActiveWindow\", \"Is\", \
         active ? String(active.desktopFileName) : \"\", active ? {title} : \"\");\n"
    )?;
    script.flush()?;
    let name = format!("viareto-{}", std::process::id());
    let ran = run(&bus, &script, &name);
    let answer = ran.map(|()| answers.recv_timeout(PATIENCE));
    let _: bool = scripting(&bus, "unloadScript", &name)?;
    Ok(answer??)
}

fn run(bus: &Connection, script: &NamedTempFile, name: &str) -> Result<(), Box<dyn Error>> {
    let path = script.path().to_string_lossy();
    let id: i32 = scripting(bus, "loadScript", &(&path, name))?;
    // Plasma 6 and Plasma 5 have the script at different places.
    let places = [format!("/Scripting/Script{id}"), format!("/{id}")];
    let ran = places.iter().any(|path| {
        let interface = Some("org.kde.kwin.Script");
        bus.call_method(Some(KWIN), path.as_str(), interface, "run", &())
            .is_ok()
    });
    ran.then_some(())
        .ok_or_else(|| word!("linux-kwin-script").into())
}

/// A connection to which scripts send apps, and the start of such a script.
fn apps_from(
    sender: Sender<Vec<String>>,
    patience: Duration,
) -> Result<(Connection, String), Box<dyn Error>> {
    let bus = connection::Builder::session()?
        .method_timeout(patience)
        .serve_at("/windows", Apps(sender))?
        .build()?;
    let own = bus.unique_name().ok_or(word!("linux-bus-name"))?;
    let start = format!(
        "function tell(windows) {{\n\
         callDBus(\"{own}\", \"/windows\", \"com.stokaro.viareto.Windows\", \"Are\", \
         windows.map(window => window.desktopFileName).join(\"\\n\"));\n}}\n"
    );
    Ok((bus, start))
}

fn script(text: &str) -> Result<NamedTempFile, std::io::Error> {
    let mut file = tempfile::Builder::new().suffix(".js").tempfile()?;
    file.write_all(text.as_bytes())?;
    file.flush()?;
    Ok(file)
}

/// The identities of the apps that have a window, on every desktop and in
/// every activity.
pub fn apps() -> Option<Vec<String>> {
    all_apps().ok()
}

fn all_apps() -> Result<Vec<String>, Box<dyn Error>> {
    let (sender, answers) = channel();
    let (bus, start) = apps_from(sender, PATIENCE)?;
    // The list has another name in the scripts of Plasma 5.
    let script = script(&format!(
        "{start}const all = workspace.windowList ? workspace.windowList() \
         : workspace.clientList();\n\
         tell(all.filter(window => window.normalWindow));\n"
    ))?;
    let name = format!("viareto-windows-{}", std::process::id());
    let ran = run(&bus, &script, &name);
    let answer = ran.map(|()| answers.recv_timeout(PATIENCE));
    let _: bool = scripting(&bus, "unloadScript", &name)?;
    Ok(answer??)
}

/// Tells which app comes to the front, beginning with the one that is there.
/// It returns when the session bus is gone.
pub fn watch(note: &dyn Fn(String)) -> Result<(), Box<dyn Error>> {
    let (sender, news) = channel();
    let (bus, start) = apps_from(sender.clone(), LONG)?;
    let text = format!(
        "{start}const front = window => tell(window ? [window] : []);\n\
         (workspace.windowActivated ?? workspace.clientActivated).connect(front);\n\
         front(workspace.activeWindow ?? workspace.activeClient);\n"
    );
    let load = move |bus: &Connection| -> Result<(), Box<dyn Error>> {
        let script = script(&text)?;
        // One of a Viareto that crashed.
        let _: bool = scripting(bus, "unloadScript", &FRONT)?;
        run(bus, &script, FRONT)?;
        // KWin may read the file only now.
        thread::sleep(PATIENCE);
        Ok(())
    };
    load(&bus)?;
    let watched = bus.clone();
    // When KWin has crashed and is back, the script is gone.
    thread::spawn(move || {
        let watch = || -> Result<(), Box<dyn Error>> {
            let changes = DBusProxy::new(&watched)?;
            for change in changes.receive_name_owner_changed_with_args(&[(0, KWIN)])? {
                if change.args()?.new_owner().is_some() {
                    load(&watched)?;
                }
            }
            Ok(())
        };
        if let Err(why) = watch() {
            eprintln!("viareto: which window is in front after a restart of KWin: {why}");
        }
        // Without the bus nobody sends anything any more.
        drop(sender);
    });
    for apps in news {
        apps.into_iter().for_each(note);
    }
    Ok(())
}

/// Takes the script of [`watch`] away.
pub fn end_watch() {
    let end = || -> Result<bool, Box<dyn Error>> {
        let bus = connection::Builder::session()?
            .method_timeout(PATIENCE)
            .build()?;
        Ok(scripting(&bus, "unloadScript", &FRONT)?)
    };
    let _ = end();
}

fn scripting<A, R>(bus: &Connection, method: &str, arguments: &A) -> zbus::Result<R>
where
    A: serde::Serialize + zbus::zvariant::DynamicType,
    R: serde::de::DeserializeOwned + zbus::zvariant::Type,
{
    let interface = Some("org.kde.kwin.Scripting");
    let answer = bus.call_method(Some(KWIN), "/Scripting", interface, method, arguments)?;
    answer.body().deserialize()
}
