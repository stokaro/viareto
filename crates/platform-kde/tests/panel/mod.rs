//! Inspect only this program's entry in the real Plasma panel. The
//! application uses ksni, and the test reads the result through GIO.

use gio::glib::{Variant, variant::ToVariant as _};
use std::thread;
use std::time::{Duration, Instant};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

pub struct Panel {
    bus: gio::DBusConnection,
    name: String,
}

impl Panel {
    pub fn new() -> Panel {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        // ksni numbers the instances in a process from one.
        let name = format!("{ITEM}-{}-1", std::process::id());
        Panel { bus, name }
    }

    fn call(
        &self,
        name: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: &Variant,
    ) -> Variant {
        self.try_call(name, path, interface, method, args)
            .unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    fn try_call(
        &self,
        name: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: &Variant,
    ) -> Result<Variant, gio::glib::Error> {
        self.bus.call_sync(
            Some(name),
            path,
            interface,
            method,
            Some(args),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        )
    }

    fn menu(&self, method: &str, args: &Variant) -> Variant {
        self.call(
            &self.name,
            "/MenuBar",
            "com.canonical.dbusmenu",
            method,
            args,
        )
    }

    pub fn visible(&self, expected: bool) {
        let until = Instant::now() + Duration::from_secs(8);
        let args = (WATCHER, "RegisteredStatusNotifierItems").to_variant();
        loop {
            // Plasma can paint the wallpaper before its watcher can
            // answer. Only poll the read. Never repeat a menu command.
            let entries =
                match self.try_call(WATCHER, "/StatusNotifierWatcher", PROPERTIES, "Get", &args) {
                    Ok(entries) => entries,
                    Err(error)
                        if Instant::now() < until
                            && (error.matches(gio::IOErrorEnum::TimedOut)
                                || error.matches(gio::DBusError::ServiceUnknown)
                                || error.matches(gio::DBusError::NameHasNoOwner)
                                || error.matches(gio::DBusError::NoReply)) =>
                    {
                        thread::sleep(Duration::from_millis(40));
                        continue;
                    }
                    Err(error) => panic!("read registered items: {error}"),
                };
            let hosts = entries
                .child_value(0)
                .as_variant()
                .unwrap()
                .get::<Vec<String>>()
                .unwrap();
            let shown = hosts
                .iter()
                .any(|id| id.split('/').next() == Some(&self.name));
            if shown == expected {
                return;
            }
            assert!(
                Instant::now() < until,
                "the panel did not change visibility to {expected}"
            );
            thread::sleep(Duration::from_millis(40));
        }
    }

    pub fn property(&self, name: &str) -> Variant {
        self.call(
            &self.name,
            "/StatusNotifierItem",
            PROPERTIES,
            "Get",
            &(ITEM, name).to_variant(),
        )
        .child_value(0)
        .as_variant()
        .unwrap()
    }

    pub fn icon(&self, expected: &str) {
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            let icon = self.property("IconName");
            if icon.str() == Some(expected) {
                return;
            }
            assert!(Instant::now() < until, "icon: {icon:?}");
            thread::sleep(Duration::from_millis(40));
        }
    }

    pub fn inspect_and_choose(&self) {
        self.menu("AboutToShow", &(0_i32,).to_variant());
        let keys: Vec<String> = Vec::new();
        let layout = self.menu("GetLayout", &(0_i32, -1_i32, keys).to_variant());
        let row = |label: &str| {
            let entries = layout.child_value(1).child_value(2);
            entries
                .iter()
                .filter_map(|row| row.as_variant())
                .find(|row| field(row, "label").as_ref().and_then(Variant::str) == Some(label))
                .unwrap_or_else(|| panic!("the panel lacks {label}"))
        };
        let heading = row("Open Links In");
        assert_eq!(
            field(&heading, "enabled").unwrap().get::<bool>(),
            Some(false)
        );
        let firefox = row("Firefox");
        assert_eq!(
            field(&firefox, "toggle-state").unwrap().get::<i32>(),
            Some(1)
        );
        let work = row("Chrome, Work");
        let picture = field(&work, "icon-data").expect("the profile badge");
        assert!(picture.fixed_array::<u8>().unwrap().starts_with(b"\x89PNG"));
        let mode = row("Mode: Work");
        assert_eq!(mode.child_value(2).n_children(), 4);
        let id = row("History").child_value(0).get::<i32>().unwrap();
        self.call(
            &self.name,
            "/StatusNotifierItem",
            ITEM,
            "ProvideXdgActivationToken",
            &("viareto-example",).to_variant(),
        );
        self.menu(
            "Event",
            &(id, "clicked", 0_i32.to_variant(), 0_u32).to_variant(),
        );
    }
}

fn field(row: &Variant, name: &str) -> Option<Variant> {
    let entry = row
        .child_value(1)
        .iter()
        .find(|pair| pair.child_value(0).str() == Some(name))?;
    entry.child_value(1).as_variant()
}
