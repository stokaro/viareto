//! A service for notices, as far as the shell can tell. It is on the bus of
//! the test and shows nothing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::gio;
use gtk::glib::Variant;
use gtk::glib::variant::ToVariant as _;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const DESCRIPTION: &str = r#"<node><interface name="org.freedesktop.Notifications">
  <method name="GetCapabilities"><arg type="as" direction="out"/></method>
  <method name="Notify">
    <arg type="s" direction="in"/><arg type="u" direction="in"/>
    <arg type="s" direction="in"/><arg type="s" direction="in"/>
    <arg type="s" direction="in"/><arg type="as" direction="in"/>
    <arg type="a{sv}" direction="in"/><arg type="i" direction="in"/>
    <arg type="u" direction="out"/>
  </method>
  <method name="CloseNotification"><arg type="u" direction="in"/></method>
</interface></node>"#;

/// The arguments of a notice in their order.
type Arguments = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, Variant>,
    i32,
);

/// A notice as the service gets it.
#[derive(Clone, Debug)]
pub struct Asked {
    /// The number of the one that it replaces.
    pub old: u32,
    pub title: String,
    pub text: String,
    /// The keys and the words of the buttons, in turn.
    pub actions: Vec<String>,
    pub entry: Option<String>,
}

pub struct Service {
    connection: gio::DBusConnection,
    pub notices: Rc<RefCell<Vec<Asked>>>,
    pub closed: Rc<RefCell<Vec<u32>>>,
    name: Option<gio::OwnerId>,
    object: Option<gio::RegistrationId>,
}

impl Service {
    /// Gives the notices the numbers from 1 on.
    pub fn start() -> Service {
        let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE);
        let connection = connection.expect("the bus of the test");
        let notices: Rc<RefCell<Vec<Asked>>> = Rc::default();
        let closed: Rc<RefCell<Vec<u32>>> = Rc::default();
        let last = Cell::new(0);
        let node = gio::DBusNodeInfo::for_xml(DESCRIPTION).expect("a description");
        let interface = node.lookup_interface(NAME).expect("the interface");
        let object = connection.register_object(PATH, &interface).method_call({
            let (notices, closed) = (notices.clone(), closed.clone());
            move |_, _, _, _, method, arguments, call| {
                let answer = match method {
                    "GetCapabilities" => (vec!["actions", "body", "body-markup"],).to_variant(),
                    "Notify" => {
                        let arguments: Option<Arguments> = arguments.get();
                        let (_, old, _, title, text, actions, hints, _) =
                            arguments.expect("the arguments of a notice");
                        let entry = hints.get("desktop-entry");
                        notices.borrow_mut().push(Asked {
                            old,
                            title,
                            text,
                            actions,
                            entry: entry.and_then(Variant::get),
                        });
                        if old == 0 {
                            last.set(last.get() + 1);
                        }
                        (if old == 0 { last.get() } else { old },).to_variant()
                    }
                    _ => {
                        closed
                            .borrow_mut()
                            .extend(arguments.child_value(0).get::<u32>());
                        ().to_variant()
                    }
                };
                call.return_value(Some(&answer));
            }
        });
        let object = object.build().expect("a free place on the bus");
        let flags = gio::BusNameOwnerFlags::NONE;
        let name = gio::bus_own_name_on_connection(&connection, NAME, flags, |_, _| {}, |_, _| {});
        Service {
            connection,
            notices,
            closed,
            name: Some(name),
            object: Some(object),
        }
    }

    /// Whether another program could take its place.
    pub fn has_another(&self) -> bool {
        let answer = self.connection.call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "ListActivatableNames",
            None,
            None,
            gio::DBusCallFlags::NONE,
            3000,
            gio::Cancellable::NONE,
        );
        let names: Option<(Vec<String>,)> = answer.expect("the bus answers").get();
        names.is_some_and(|(names,)| names.iter().any(|name| name == NAME))
    }

    fn say(&self, signal: &str, values: &Variant) {
        let said = self
            .connection
            .emit_signal(None, PATH, NAME, signal, Some(values));
        said.expect("the bus takes the signal");
    }

    /// The user presses the notice or a button of it.
    pub fn press(&self, number: u32, action: &str, token: Option<&str>) {
        if let Some(token) = token {
            self.say("ActivationToken", &(number, token).to_variant());
        }
        self.say("ActionInvoked", &(number, action).to_variant());
        self.say("NotificationClosed", &(number, 2_u32).to_variant());
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if let Some(name) = self.name.take() {
            gio::bus_unown_name(name);
        }
        if let Some(object) = self.object.take() {
            let removed = self.connection.unregister_object(object);
            removed.expect("the object was there");
        }
    }
}
