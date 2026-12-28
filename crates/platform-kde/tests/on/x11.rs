//! Run only on a private Xvfb desktop. The test drives the server as
//! another X client, including when Viareto has no active window.
use super::*;
use viareto_ui_model::{KeyName, Listened, Modifier, Shortcut, Taken};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, GrabMode, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT, ModMask,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const TRAY: Surface = Surface::TrayMenu;
const PICKER: Surface = Surface::Picker;
// XKB keycodes on the test server.
const ESCAPE: u8 = 9;
const SPACE: u8 = 65;
const BACKSPACE: u8 = 22;
const W: u8 = 25;
const CONTROL: u8 = 37;
const SHIFT: u8 = 50;
const C: u8 = 54;
const ALT: u8 = 64;
const CAPS_LOCK: u8 = 66;
const NUM_LOCK: u8 = 77;
const OPEN: [u8; 3] = [CONTROL, ALT, W];

struct Hand {
    connection: RustConnection,
    root: u32,
}

impl Hand {
    fn new() -> Self {
        let display = env::var("DISPLAY").unwrap();
        assert!(display.starts_with(':'));
        assert_eq!(env::var("VIARETO_TEST_KDE_X11").unwrap(), display);
        assert_eq!(env::var("QT_QPA_PLATFORM").as_deref(), Ok("xcb"));
        assert_eq!(env::var("XDG_SESSION_TYPE").as_deref(), Ok("x11"));
        assert!(env::var_os("WAYLAND_DISPLAY").is_none());
        let (connection, screen) = x11rb::connect(None).unwrap();
        let root = connection.setup().roots[screen].root;
        Self { connection, root }
    }

    fn send(&self, kind: u8, detail: u8) {
        self.connection
            .xtest_fake_input(kind, detail, 0, self.root, 570, 430, 0)
            .unwrap()
            .check()
            .unwrap();
    }

    fn move_to(&self, x: i16, y: i16) {
        self.connection
            .xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, self.root, x, y, 0)
            .unwrap()
            .check()
            .unwrap();
    }

    fn click(&self, button: u8) {
        self.send(BUTTON_PRESS_EVENT, button);
        self.send(BUTTON_RELEASE_EVENT, button);
    }

    fn keys(&self, codes: &[u8]) {
        for &code in codes {
            self.send(KEY_PRESS_EVENT, code);
        }
        for &code in codes.iter().rev() {
            self.send(KEY_RELEASE_EVENT, code);
        }
    }

    fn take(&self, code: u8) -> bool {
        let mode = GrabMode::ASYNC;
        self.connection
            .grab_key(
                false,
                self.root,
                ModMask::CONTROL | ModMask::M1,
                code,
                mode,
                mode,
            )
            .unwrap()
            .check()
            .is_ok()
    }
}

/// A Plasma Wayland session may also set DISPLAY. Only the portal
/// should handle shortcuts in that session.
pub(super) fn no_xwayland_grab(receiver: &Receiver<Signal>) {
    let keys = Shortcut::new(&[Modifier::Control, Modifier::Alt], KeyName::Place("KeyW"));
    PlasmaShell.listen(&[("menu".into(), keys.clone())]);
    assert_eq!(
        receiver.recv_timeout(WAIT),
        Ok(Signal::Listening(vec![Listened {
            key: "menu".into(),
            shortcut: keys,
            result: Err(Taken::NoXServer),
        }]))
    );
    PlasmaShell.listen(&[]);
    assert_eq!(
        receiver.recv_timeout(WAIT),
        Ok(Signal::Listening(Vec::new()))
    );
}

pub(super) fn exercise(receiver: &Receiver<Signal>, shots: &Pictures) {
    let hand = Hand::new();
    placement(receiver, shots, &hand);
    let tray = Screen::new(TRAY, samples::content(TRAY)).unwrap();
    PlasmaShell.show(tray.frame());
    let panel = crate::panel::Panel::new();
    panel.visible(true);
    hand.send(KEY_PRESS_EVENT, SHIFT);
    panel.inspect_and_choose();
    assert_eq!(receiver.recv_timeout(WAIT), Ok(Signal::Opening(TRAY)));
    let chosen = receiver.recv_timeout(WAIT);
    hand.send(KEY_RELEASE_EVENT, SHIFT);
    let Ok(Signal::WithToken(token, command)) = chosen else {
        panic!("no command from the panel: {chosen:?}")
    };
    assert_eq!(token, "viareto-example");
    let Signal::Used(event) = *command else {
        panic!("no event")
    };
    assert_eq!(tray.check(&event), Ok(()));
    assert_eq!(
        event.action,
        Action::Used("history".into(), Change::Pressed(vec![Modifier::Shift]))
    );
    shortcuts(receiver, &hand, shots, &tray);
    PlasmaShell.hide(TRAY);
}

fn placement(receiver: &Receiver<Signal>, shots: &Pictures, hand: &Hand) {
    hand.send(MOTION_NOTIFY_EVENT, 0);
    let screen = Screen::new(PICKER, samples::content(PICKER)).unwrap();
    PlasmaShell.show(screen.frame());
    use_control(PICKER, "firefox", Operation::UnderPointer);
    // Two clicks at the same place. Only the secondary click can open
    // the menu. The primary one could belong to the original link.
    hand.click(1);
    hand.click(3);
    use_control(PICKER, "firefox/private", Operation::Visible);
    use_control(PICKER, "firefox/private", Operation::Click);
    expect(
        receiver,
        &screen,
        "firefox/private",
        Change::Pressed(Vec::new()),
    );
    PlasmaShell.hide(PICKER);
    use_control(PICKER, "", Operation::Hidden);
    let screen = Screen::new(PICKER, samples::content(PICKER)).unwrap();
    PlasmaShell.show(screen.frame());
    use_control(PICKER, "firefox", Operation::UnderPointer);
    hand.click(1);
    use_control(PICKER, "chrome:work", Operation::Click);
    expect(
        receiver,
        &screen,
        "chrome:work",
        Change::Pressed(Vec::new()),
    );
    PlasmaShell.hide(PICKER);
    use_control(PICKER, "", Operation::Hidden);

    // Qt Test moves the pointer to the control it clicks. Show a new
    // question for the picture, with the pointer at the original link.
    hand.send(MOTION_NOTIFY_EVENT, 0);
    if shots.is_some() {
        let screen = Screen::new(PICKER, samples::content(PICKER)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(PICKER, "firefox", Operation::UnderPointer);
        take(shots, PICKER, "x11-pointer");
        PlasmaShell.hide(PICKER);
        use_control(PICKER, "", Operation::Hidden);
    }

    let Content::Picker(mut quiet) = samples::content(PICKER) else {
        unreachable!()
    };
    quiet.quiet = Some("Click here to use the keys".into());
    let screen = Screen::new(PICKER, Content::Picker(quiet)).unwrap();
    PlasmaShell.show(screen.frame());
    use_control(PICKER, "firefox", Operation::BesidePointer);
    take(shots, PICKER, "x11-quiet");
    PlasmaShell.hide(PICKER);
    use_control(PICKER, "", Operation::Hidden);
}

fn shortcuts(receiver: &Receiver<Signal>, hand: &Hand, shots: &Pictures, tray: &Screen) {
    let keys = |place| Shortcut::new(&[Modifier::Control, Modifier::Alt], KeyName::Place(place));
    let menu = (viareto_ui_model::Key::from("menu"), keys("KeyW"));
    let listened = Listened {
        key: menu.0.clone(),
        shortcut: menu.1.clone(),
        result: Ok(()),
    };
    let listening = || {
        assert_eq!(
            receiver.recv_timeout(WAIT),
            Ok(Signal::Listening(vec![listened.clone()]))
        )
    };
    let pressed = |closed_menu| {
        assert_eq!(
            receiver.recv_timeout(WAIT),
            Ok(Signal::Shortcut {
                key: "menu".into(),
                closed_menu
            })
        )
    };
    assert!(hand.take(C));
    PlasmaShell.listen(&[("open".into(), keys("KeyC")), menu.clone()]);
    assert_eq!(
        receiver.recv_timeout(WAIT),
        Ok(Signal::Listening(vec![
            Listened {
                key: "open".into(),
                shortcut: keys("KeyC"),
                result: Err(Taken::ByApp)
            },
            listened.clone(),
        ]))
    );
    hand.keys(&[CONTROL, ALT, C]);
    hand.keys(&[CONTROL, W]);
    hand.keys(&[CONTROL, ALT, SHIFT, W]);
    for lock in [CAPS_LOCK, NUM_LOCK] {
        hand.keys(&[lock]);
        hand.keys(&OPEN);
        hand.keys(&[lock]);
        pressed(false);
        thread::sleep(Duration::from_millis(25));
    }

    PlasmaShell.listen(std::slice::from_ref(&menu));
    listening();
    let open = |x, y| {
        hand.move_to(x, y);
        PlasmaShell.open_menu();
        assert_eq!(receiver.recv_timeout(WAIT), Ok(Signal::Opening(TRAY)));
        use_control(TRAY, "history", Operation::MenuAtPointer);
    };
    open(92, 83);
    take(shots, TRAY, "x11");
    hand.keys(&[ESCAPE]);
    use_control(TRAY, "", Operation::Hidden);
    open(1350, 950);
    // Hover into the submenu and choose through the X server. A
    // directly injected Qt event would bypass the window's shape.
    use_control(TRAY, "submenu/Mode: Work", Operation::PointAtMenu);
    use_control(TRAY, "mode/default", Operation::PointAtMenu);
    take(shots, TRAY, "x11-edge");
    hand.click(1);
    expect(receiver, tray, "mode/default", Change::Pressed(Vec::new()));
    use_control(TRAY, "", Operation::Hidden);
    open(92, 83);
    hand.send(KEY_PRESS_EVENT, ALT);
    use_control(TRAY, "primary/firefox=Start Firefox", Operation::HasText);
    hand.send(KEY_RELEASE_EVENT, ALT);
    use_control(TRAY, "primary/firefox=Firefox", Operation::HasText);
    hand.send(KEY_PRESS_EVENT, CONTROL);
    hand.send(KEY_PRESS_EVENT, ALT);
    use_control(TRAY, "primary/firefox=Start Firefox", Operation::HasText);
    hand.keys(&[W]);
    hand.send(KEY_RELEASE_EVENT, ALT);
    hand.send(KEY_RELEASE_EVENT, CONTROL);
    pressed(true);
    use_control(TRAY, "", Operation::Hidden);

    let Content::Form(mut settings) = samples::content(SETTINGS) else {
        unreachable!()
    };
    settings.page = "shortcuts".into();
    let screen = Screen::new(SETTINGS, Content::Form(settings)).unwrap();
    // Fit the field on the same display at fractional scale, too.
    let extent = viareto_ui_model::Extent {
        width: 800,
        height: 540,
    };
    PlasmaShell.size(&[(SETTINGS, extent)]);
    PlasmaShell.show(screen.frame());
    use_control(SETTINGS, "800x540", Operation::InitialSize);
    use_control(SETTINGS, "", Operation::Active);
    let record = || {
        use_control(SETTINGS, "key-menu", Operation::PointAtRecorder);
        hand.click(1);
        use_control(SETTINGS, "key-menu", Operation::Recording);
    };
    record();
    hand.send(MOTION_NOTIFY_EVENT, 0);
    for &code in &OPEN {
        hand.send(KEY_PRESS_EVENT, code);
    }
    // The server can repeat a held key. A change and the next
    // registration both have to wait for the real release.
    assert_eq!(
        receiver.recv_timeout(Duration::from_millis(850)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    for &code in OPEN.iter().rev() {
        hand.send(KEY_RELEASE_EVENT, code);
    }
    expect(
        receiver,
        &screen,
        "key-menu",
        Change::Recorded(Some(menu.1.clone())),
    );
    listening();
    hand.keys(&OPEN);
    pressed(false);
    let previous = || {
        use_control(SETTINGS, "key-open-copied=Ctrl+Alt+O", Operation::Sequence);
        use_control(SETTINGS, "key-open-copied", Operation::FocusRecorder);
        hand.keys(&[SPACE]);
        use_control(SETTINGS, "key-open-copied", Operation::Recording);
    };
    previous();
    hand.keys(&[ESCAPE]);
    listening();
    previous();
    hand.keys(&[BACKSPACE]);
    expect(receiver, &screen, "key-open-copied", Change::Recorded(None));
    listening();
    record();
    PlasmaShell.hide(SETTINGS);
    listening();
    use_control(SETTINGS, "", Operation::Hidden);
    assert!(!hand.take(W));
    PlasmaShell.listen(&[]);
    assert_eq!(
        receiver.recv_timeout(WAIT),
        Ok(Signal::Listening(Vec::new()))
    );
    assert!(hand.take(W));

    // Closing an untouched window at 150% must not report a spurious
    // resize. An actual resize on the same display still reaches the app.
    PlasmaShell.show(screen.frame());
    use_control(SETTINGS, "800x540", Operation::InitialSize);
    use_control(SETTINGS, "", Operation::Active);
    use_control(SETTINGS, "702x482", Operation::Resize);
    PlasmaShell.hide(SETTINGS);
    let Ok(Signal::Sized(SETTINGS, size)) = receiver.recv_timeout(WAIT) else {
        panic!("no size after a resize")
    };
    assert!(
        size.width.abs_diff(702) <= 1 && size.height.abs_diff(482) <= 1,
        "{size:?}"
    );
    use_control(SETTINGS, "", Operation::Hidden);
}
