//! A panel with a tray, as far as the shell can tell. It is on a bus of its
//! own, so the desktop of the person who runs the test is not part of it.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::gio;
use gtk::glib::Variant;
use gtk::glib::variant::ToVariant as _;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
const DESCRIPTION: &str = r#"<node><interface name="org.kde.StatusNotifierWatcher">
  <method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
  <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
</interface></node>"#;

pub struct Host {
    connection: gio::DBusConnection,
    items: Rc<RefCell<Vec<String>>>,
    name: Option<gio::OwnerId>,
    object: Option<gio::RegistrationId>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop();
        if let Some(object) = self.object.take() {
            let removed = self.connection.unregister_object(object);
            removed.expect("the object was there");
        }
    }
}

/// An entry of the menu as the panel gets it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub icon: String,
    pub picture: Vec<u8>,
}

impl Host {
    /// The bus has to be there. Nothing is in the tray yet.
    pub fn new() -> Host {
        let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE);
        let connection = connection.expect("the bus of the test");
        let items: Rc<RefCell<Vec<String>>> = Rc::default();
        let node = gio::DBusNodeInfo::for_xml(DESCRIPTION).expect("a description");
        let interface = node.lookup_interface(WATCHER).expect("the interface");
        let registered = connection
            .register_object("/StatusNotifierWatcher", &interface)
            .method_call({
                let items = items.clone();
                move |_, _, _, _, _, arguments, call| {
                    let name = arguments.child_value(0).get::<String>();
                    items.borrow_mut().extend(name);
                    call.return_value(None);
                }
            })
            .property(|_, _, _, _, _| true.to_variant())
            .build();
        let object = registered.expect("a free place on the bus");
        Host {
            connection,
            items,
            name: None,
            object: Some(object),
        }
    }

    /// The panel starts.
    pub fn start(&mut self) {
        let flags = gio::BusNameOwnerFlags::NONE;
        let name =
            gio::bus_own_name_on_connection(&self.connection, WATCHER, flags, |_, _| {}, |_, _| {});
        self.name = Some(name);
    }

    /// The panel ends, and forgets its icons.
    pub fn stop(&mut self) {
        if let Some(name) = self.name.take() {
            gio::bus_unown_name(name);
        }
        self.items.borrow_mut().clear();
    }

    /// The icon that came last, if its program is still there.
    pub fn item(&self) -> Option<String> {
        let item = self.items.borrow().last().cloned()?;
        let arguments = (&item,).to_variant();
        let bus = ("org.freedesktop.DBus", "/org/freedesktop/DBus");
        let answer = self.call(bus.0, bus.1, bus.0, "NameHasOwner", &arguments);
        answer.child_value(0).get::<bool>()?.then_some(item)
    }

    fn call(
        &self,
        name: &str,
        path: &str,
        interface: &str,
        method: &str,
        arguments: &Variant,
    ) -> Variant {
        let answer = self.connection.call_sync(
            Some(name),
            path,
            interface,
            method,
            Some(arguments),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        );
        answer.unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    pub fn property(&self, name: &str) -> Variant {
        let item = self.item().expect("an icon in the tray");
        let arguments = ("org.kde.StatusNotifierItem", name).to_variant();
        let properties = "org.freedesktop.DBus.Properties";
        let answer = self.call(&item, ITEM, properties, "Get", &arguments);
        answer.child_value(0).as_variant().expect("a value")
    }

    fn ask_menu(&self, method: &str, arguments: &Variant) -> Variant {
        let item = self.item().expect("an icon in the tray");
        self.call(&item, MENU, "com.canonical.dbusmenu", method, arguments)
    }

    /// Opens the menu and reads it. The entries of a submenu follow it.
    pub fn open(&self) -> Vec<Entry> {
        self.ask_menu("AboutToShow", &(0_i32,).to_variant());
        let names: Vec<String> = Vec::new();
        let layout = self.ask_menu("GetLayout", &(0_i32, -1_i32, names).to_variant());
        let mut entries = Vec::new();
        read(&layout.child_value(1), &mut entries);
        entries
    }

    /// Lets the next thing that the user chooses open a window.
    pub fn pass(&self, token: &str) {
        let item = self.item().expect("an icon in the tray");
        let interface = "org.kde.StatusNotifierItem";
        let method = "ProvideXdgActivationToken";
        self.call(&item, ITEM, interface, method, &(token,).to_variant());
    }

    pub fn choose(&self, label: &str) {
        let entries = self.open();
        let entry = entries.iter().find(|entry| entry.label == label);
        let entry = entry.unwrap_or_else(|| panic!("{label} in {entries:?}"));
        let nothing = 0_i32.to_variant();
        let arguments = (entry.id, "clicked", nothing, 0_u32).to_variant();
        self.ask_menu("Event", &arguments);
    }
}

fn read(node: &Variant, entries: &mut Vec<Entry>) {
    let children = node.child_value(2);
    for child in children.iter().filter_map(|child| child.as_variant()) {
        let properties = child.child_value(1);
        let find = |name: &str| {
            let mut all = properties.iter();
            let entry = all.find(|entry| entry.child_value(0).str() == Some(name))?;
            entry.child_value(1).as_variant()
        };
        let text = |name| find(name).and_then(|value| value.get::<String>());
        if text("type").as_deref() != Some("separator") {
            let has_mark = text("toggle-type").is_some_and(|kind| !kind.is_empty());
            let state = find("toggle-state").and_then(|state| state.get::<i32>());
            entries.push(Entry {
                id: child.child_value(0).get().expect("a number"),
                label: text("label").unwrap_or_default(),
                enabled: find("enabled").and_then(|value| value.get()) != Some(false),
                checked: has_mark.then_some(state == Some(1)),
                icon: text("icon-name").unwrap_or_default(),
                picture: find("icon-data")
                    .and_then(|data| data.fixed_array::<u8>().ok().map(<[u8]>::to_vec))
                    .unwrap_or_default(),
            });
        }
        read(&child, entries);
    }
}
