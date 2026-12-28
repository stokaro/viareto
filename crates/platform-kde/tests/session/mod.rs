//! Exercise the real bus from the test thread, after the windows have
//! finished. Only use the name while this test process owns it.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use gio::glib::variant::ToVariant as _;
use viareto_platform_kde::PlasmaShell;
use viareto_ui_model::{Arrived, Notice, Sender, Shell as _, Signal};

const ID: &str = "com.stokaro.viareto";
const BUS: &str = "org.freedesktop.DBus";
const WAIT: Duration = Duration::from_secs(8);

pub fn exercise(receive: &Receiver<Signal>) {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
    let call = |name: &str, path: &str, interface: &str, method: &str, args| {
        bus.call_sync(
            Some(name),
            path,
            interface,
            method,
            Some(&args),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            3000,
            gio::Cancellable::NONE,
        )
        .unwrap_or_else(|error| panic!("{method}: {error}"))
    };
    let owner = |method| {
        call(
            BUS,
            "/org/freedesktop/DBus",
            BUS,
            method,
            (ID,).to_variant(),
        )
    };
    let process = std::process::id();
    assert_eq!(owner("GetConnectionUnixProcessID").get(), Some((process,)));

    let open = |method: &str, args| {
        call(
            ID,
            "/com/stokaro/viareto",
            "org.freedesktop.Application",
            method,
            args,
        );
    };
    let token = "viareto-example";
    let args = HashMap::from([("activation-token", token.to_variant())]);
    let links = vec![
        "https://one.example/".to_owned(),
        "https://two.example/".to_owned(),
    ];
    open("Open", (&links, &args).to_variant());
    let arrived = Arrived {
        links,
        sender: Sender::Process(process),
        clicked: true,
        ..Arrived::default()
    };
    assert_eq!(
        receive.recv_timeout(WAIT),
        Ok(Signal::WithToken(
            token.into(),
            Box::new(Signal::Arrived(arrived))
        ))
    );
    open(
        "Activate",
        (HashMap::<String, gio::glib::Variant>::new(),).to_variant(),
    );
    assert_eq!(receive.recv_timeout(WAIT), Ok(Signal::Reopened));

    PlasmaShell.ask_for_notices();
    assert_eq!(receive.recv_timeout(WAIT), Ok(Signal::Notices(Ok(()))));
    let notice = Notice {
        key: "test".into(),
        action: "Show".into(),
        title: "Test".into(),
        text: "A test on a private display".into(),
        buttons: vec![],
    };
    PlasmaShell.notify(&notice);
    assert_eq!(receive.recv_timeout(WAIT), Ok(Signal::Notices(Ok(()))));
    PlasmaShell.withdraw(&notice.key);

    PlasmaShell.close();
    let start = Instant::now();
    while owner("NameHasOwner").get() != Some((false,)) {
        assert!(start.elapsed() < WAIT, "the name is still taken");
        thread::sleep(Duration::from_millis(30));
    }
}
