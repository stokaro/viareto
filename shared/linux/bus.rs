//! Viareto on the session bus. A desktop that starts applications through
//! D-Bus passes links and starts to the interface `org.freedesktop.Application`,
//! see <https://specifications.freedesktop.org/desktop-entry/latest/dbus.html>.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::desktop_io::{self as gio, glib, prelude::*};
use viareto_ui_model::{Arrived, Sender, ShellProblem, Signal};

use crate::shell::{ID, report};

/// How long a program that only stands in waits for the next call.
const PATIENCE: Duration = Duration::from_secs(10);

thread_local! {
    /// When the last call came.
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// What the desktop says about a call.
type About = HashMap<String, glib::Variant>;

/// The name of the application with slashes, as the specification wants it.
const PATH: &str = "/com/stokaro/viareto";

const INTERFACE: &str = "
<node>
  <interface name='org.freedesktop.Application'>
    <method name='Activate'>
      <arg type='a{sv}' name='platform_data' direction='in'/>
    </method>
    <method name='Open'>
      <arg type='as' name='uris' direction='in'/>
      <arg type='a{sv}' name='platform_data' direction='in'/>
    </method>
    <method name='ActivateAction'>
      <arg type='s' name='action_name' direction='in'/>
      <arg type='av' name='parameter' direction='in'/>
      <arg type='a{sv}' name='platform_data' direction='in'/>
    </method>
  </interface>
</node>";

/// The name on the bus, as long as this is there.
pub struct Name(gio::DBusConnection);

impl Name {
    pub fn on_close(&self, closed: impl Fn() + Send + Sync + 'static) {
        self.0.connect_closed(move |_, _, _| closed());
    }
}

impl Drop for Name {
    fn drop(&mut self) {
        // A bus that has ended knows no names.
        let _ = ask(&self.0, "ReleaseName", (ID,).to_variant());
    }
}

/// Takes the name of the application, or waits until the program that has it
/// ends. Without a bus links come on the command line only.
pub fn offer() -> Option<Name> {
    match own(false) {
        Ok(name) => name,
        Err(error) => {
            report(Signal::Failed(ShellProblem::Bus(error.to_string())));
            None
        }
    }
}

/// Takes the calls until none came for a while. Another program that has the
/// name gets them.
pub fn stand_in() -> Result<(), glib::Error> {
    let Some(name) = own(true)? else {
        return Ok(());
    };
    let main = glib::MainLoop::new(None, false);
    let ended = main.clone();
    name.on_close(move || ended.quit());
    let ended = main.clone();
    LAST.set(Some(Instant::now()));
    let timer = glib::timeout_add_local(PATIENCE / 10, move || {
        if LAST.get().is_some_and(|last| last.elapsed() >= PATIENCE) {
            ended.quit();
        }
        glib::ControlFlow::Continue
    });
    main.run();
    timer.remove();
    drop(name);
    // The bus sends no call after this, but one can be here already.
    while main.context().iteration(false) {}
    Ok(())
}

/// Offers the interface and then takes the name, because the bus delivers the
/// calls that wait as soon as somebody has it. `None` when another program has
/// the name and this one is `only_now` ready for it.
fn own(only_now: bool) -> Result<Option<Name>, glib::Error> {
    // The application object of GTK has an interface with the same name on the
    // shared connection. It would take the links and forget them.
    let bus = gio::DBusConnection::for_address_sync(
        &gio::dbus_address_get_for_bus_sync(gio::BusType::Session, gio::Cancellable::NONE)?,
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        gio::Cancellable::NONE,
    )?;
    let node = gio::DBusNodeInfo::for_xml(INTERFACE)?;
    let interface = node.lookup_interface("org.freedesktop.Application");
    let interface = interface.expect("the text above has it");
    let object = bus.register_object(PATH, &interface).method_call(
        |bus, sender, _, _, method, arguments, invocation| match read(method, &arguments) {
            Some(mut signal) => {
                LAST.set(Some(Instant::now()));
                if let Some(process) = sender.and_then(|name| process_of(&bus, name)) {
                    came_from(&mut signal, process);
                }
                // The caller may end after the answer, and its process says
                // which app it is.
                report(signal);
                invocation.return_value(None);
            }
            None => invocation.return_dbus_error(
                "org.freedesktop.DBus.Error.InvalidArgs",
                "Viareto has no such action",
            ),
        },
    );
    object.build()?;
    let flags = if only_now { DO_NOT_QUEUE } else { 0 };
    let answer = ask(&bus, "RequestName", (ID, flags).to_variant())?;
    let is_taken = answer.get() == Some((EXISTS,));
    Ok((!is_taken).then_some(Name(bus)))
}

// The numbers of the bus for `RequestName`.
const DO_NOT_QUEUE: u32 = 4;
const EXISTS: u32 = 3;

/// Calls the bus itself.
fn ask(
    bus: &gio::DBusConnection,
    method: &str,
    arguments: glib::Variant,
) -> Result<glib::Variant, glib::Error> {
    bus.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        method,
        Some(&arguments),
        None,
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
}

/// The process behind a name on the bus.
fn process_of(bus: &gio::DBusConnection, name: &str) -> Option<u32> {
    let answer = ask(bus, "GetConnectionUnixProcessID", (name,).to_variant()).ok()?;
    let (process,): (u32,) = answer.get()?;
    Some(process)
}

fn came_from(signal: &mut Signal, process: u32) {
    match signal {
        Signal::Arrived(arrived) => arrived.sender = Sender::Process(process),
        Signal::WithToken(_, signal) => came_from(signal, process),
        _ => {}
    }
}

/// What a call says. `None` for an action, because the desktop entry has none.
fn read(method: &str, arguments: &glib::Variant) -> Option<Signal> {
    let (signal, about) = match method {
        "Activate" => {
            let (about,): (About,) = arguments.get()?;
            (Signal::Reopened, about)
        }
        "Open" => {
            let (links, about): (Vec<String>, About) = arguments.get()?;
            let arrived = Arrived {
                links,
                ..Arrived::default()
            };
            (Signal::Arrived(arrived), about)
        }
        _ => return None,
    };
    // The second name is the one of X11.
    let token = ["activation-token", "desktop-startup-id"]
        .into_iter()
        .find_map(|name| about.get(name)?.get::<String>())
        .filter(|token| !token.is_empty());
    Some(match (token, signal) {
        // A program gets a token for a click or a key of the user. Without
        // one it may have opened the link by itself.
        (Some(token), Signal::Arrived(arrived)) => {
            let arrived = Arrived {
                clicked: true,
                ..arrived
            };
            Signal::WithToken(token, Box::new(Signal::Arrived(arrived)))
        }
        (Some(token), signal) => Signal::WithToken(token, Box::new(signal)),
        (None, signal) => signal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about<const N: usize>(values: [(&str, glib::Variant); N]) -> About {
        values.map(|(name, value)| (name.to_owned(), value)).into()
    }

    #[test]
    fn a_call_is_a_signal_with_its_token() {
        let link = "https://a.example/";
        let arrived = Signal::Arrived(Arrived {
            links: vec![link.to_owned()],
            ..Arrived::default()
        });
        let clicked = Signal::Arrived(Arrived {
            links: vec![link.to_owned()],
            clicked: true,
            ..Arrived::default()
        });
        let with = |token: &str, signal: &Signal| {
            Signal::WithToken(token.to_owned(), Box::new(signal.clone()))
        };
        let open = |about: About| read("Open", &(vec![link], about).to_variant());
        assert_eq!(open(About::new()), Some(arrived.clone()));
        let token = ("activation-token", "t".to_variant());
        let old = ("desktop-startup-id", "x".to_variant());
        assert_eq!(open(about([token.clone()])), Some(with("t", &clicked)));
        assert_eq!(open(about([old.clone()])), Some(with("x", &clicked)));
        assert_eq!(open(about([token.clone(), old])), Some(with("t", &clicked)));
        // A value of another type, and an empty one, are no token.
        for value in [7.to_variant(), "".to_variant()] {
            assert_eq!(
                open(about([("activation-token", value)])),
                Some(arrived.clone())
            );
        }

        let start = |about: About| read("Activate", &(about,).to_variant());
        assert_eq!(start(About::new()), Some(Signal::Reopened));
        assert_eq!(start(about([token])), Some(with("t", &Signal::Reopened)));
    }

    #[test]
    fn a_call_that_viareto_does_not_know_is_refused() {
        let action = ("quit", Vec::<glib::Variant>::new(), About::new());
        assert_eq!(read("ActivateAction", &action.to_variant()), None);
        assert_eq!(read("Open", &("text",).to_variant()), None);
        assert_eq!(read("Activate", &().to_variant()), None);
    }
}
