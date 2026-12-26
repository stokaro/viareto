//! The active window under KWin.
//!
//! Wayland shows a program no windows but its own. KWin runs scripts that
//! know the active one, and it takes a script over the session bus, so
//! nothing has to be installed. The script answers once and is gone.
//! <https://develop.kde.org/docs/plasma/kwin/api/>

use std::error::Error;
use std::io::Write as _;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use zbus::blocking::{Connection, connection};

const KWIN: &str = "org.kde.KWin";

/// KWin answers within a few milliseconds, and the user waits for the link.
const PATIENCE: Duration = Duration::from_millis(100);

/// Where the script sends its answer.
struct Answer(Sender<Active>);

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
    let own = bus.unique_name().ok_or("the bus gave no name")?;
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
    let id: i32 = scripting(
        &bus,
        "loadScript",
        &(&script.path().to_string_lossy(), &name),
    )?;
    // Plasma 6 and Plasma 5 have the script at different places.
    let ran = [format!("/Scripting/Script{id}"), format!("/{id}")]
        .iter()
        .any(|path| {
            let interface = Some("org.kde.kwin.Script");
            bus.call_method(Some(KWIN), path.as_str(), interface, "run", &())
                .is_ok()
        });
    let answer = ran.then(|| answers.recv_timeout(PATIENCE));
    let _: bool = scripting(&bus, "unloadScript", &name)?;
    Ok(answer.ok_or("KWin did not run the script")??)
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
