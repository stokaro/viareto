//! A prototype of the macOS shell for issue #2: AppKit through `objc2`, drawn
//! from the samples of `viareto-ui-model`.
//!
//! - `shoot FOLDER` draws each surface into a picture, light and dark,
//!   without a window on the screen.
//! - `time` measures how long the picker takes to appear.
//! - `show SURFACE` opens one surface and prints its events.

mod controls;
mod form;
mod list;
mod picker;

use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationPolicy, NSBitmapImageFileType, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary, NSPoint, NSRunLoop};
use viareto_ui_model::{Action, Change, Content, Event, Key, Screen, Surface, samples};

thread_local! {
    /// The open surface. The controls report to it.
    static OPEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

/// Every control reports here.
fn used(key: &str, change: Change) {
    OPEN.with_borrow(|open| {
        let Some(screen) = open else { return };
        let event = Event {
            surface: screen.frame().surface,
            serial: screen.frame().serial,
            action: Action::Used(Key::new(key), change),
        };
        println!("{:?} -> {:?}", event.action, screen.check(&event));
    });
}

/// The sample, with six entries in the picker as issue #2 asks.
fn sample(surface: Surface) -> Content {
    let mut content = samples::content(surface);
    if let Content::Picker(picker) = &mut content {
        let two = picker.entries.clone();
        for (index, name) in ["Safari", "Chrome", "Vivaldi", "Reader"].iter().enumerate() {
            let mut entry = two[index % 2].clone();
            entry.key = Key::new(format!("more/{index}"));
            entry.name = (*name).to_owned();
            entry.label = (*name).to_owned();
            entry.digit = char::from_digit(index as u32 + 3, 10);
            entry.letter = None;
            entry.menu.clear();
            picker.entries.push(entry);
        }
        assert_eq!(picker.entries.len(), 6);
    }
    content
}

fn window(mtm: MainThreadMarker, surface: Surface, page: Option<&str>) -> Retained<NSWindow> {
    let mut content = sample(surface);
    if let (Content::Form(form), Some(page)) = (&mut content, page) {
        form.page = page.into();
    }
    let window = match &content {
        Content::Form(form) => form::window(mtm, form),
        Content::Picker(picker) => picker::window(mtm, picker),
        _ => panic!("the prototype does not draw {}", surface.name()),
    };
    OPEN.set(Screen::new(surface, content));
    window
}

/// Draws the window with its title bar into a file.
fn shoot(window: &NSWindow, file: &Path) {
    let content = window.contentView().expect("a window with content");
    // SAFETY: the superview is only used while the window lives.
    let frame: Retained<NSView> = unsafe { content.superview() }.unwrap_or(content);
    frame.layoutSubtreeIfNeeded();
    let bounds = frame.bounds();
    let picture = frame
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("a picture of the view");
    frame.cacheDisplayInRect_toBitmapImageRep(bounds, &picture);
    // SAFETY: no properties are passed.
    let data = unsafe {
        picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .expect("a PNG");
    std::fs::write(file, data.to_vec()).expect("the file is written");
    println!("{}", file.display());
}

fn wait(duration: Duration) {
    let until = NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64());
    // SAFETY: the mode is a constant of the system.
    unsafe { NSRunLoop::currentRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &until) };
}

fn time(mtm: MainThreadMarker) {
    let start = Instant::now();
    let panel = window(mtm, Surface::Picker, None);
    println!("the panel is built in {:?}", start.elapsed());
    // Beside every display, so that the measurement disturbs nobody. A window
    // without a title bar may be there.
    panel.setFrameOrigin(NSPoint::new(-9000.0, -9000.0));
    let mut times = Vec::new();
    for _ in 0..20 {
        // A new link: new content in the panel that is hidden and kept.
        let start = Instant::now();
        let Content::Picker(description) = sample(Surface::Picker) else {
            unreachable!()
        };
        picker::fill(mtm, &panel, &description);
        panel.orderFrontRegardless();
        panel.displayIfNeeded();
        objc2_quartz_flush();
        times.push(start.elapsed());
        wait(Duration::from_millis(30));
        panel.orderOut(None);
        wait(Duration::from_millis(30));
    }
    println!("the first link: {:?}", times[0]);
    times.sort();
    println!(
        "median {:?}, slowest {:?}",
        times[times.len() / 2],
        times[times.len() - 1]
    );
}

/// Sends what is drawn to the window server now.
fn objc2_quartz_flush() {
    let class = objc2::class!(CATransaction);
    // SAFETY: `+[CATransaction flush]` takes nothing and returns nothing.
    unsafe {
        let () = objc2::msg_send![class, flush];
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    match words.as_slice() {
        ["shoot", folder] => {
            for (name, dark) in [("light", false), ("dark", true)] {
                // SAFETY: both names are constants of the system.
                let look = unsafe {
                    if dark {
                        NSAppearanceNameDarkAqua
                    } else {
                        NSAppearanceNameAqua
                    }
                };
                let look = NSAppearance::appearanceNamed(look);
                app.setAppearance(look.as_deref());
                for (surface, page, file) in [
                    (Surface::Picker, None, "picker"),
                    (Surface::Settings, Some("general"), "settings-general"),
                    (Surface::Settings, Some("browsers"), "settings-browsers"),
                    (Surface::Settings, Some("rules"), "settings-rules"),
                    (Surface::RuleEditor, None, "rule-editor"),
                    (Surface::ScriptEditor, None, "script-editor"),
                    (Surface::Welcome, None, "welcome"),
                ] {
                    let window = window(mtm, surface, page);
                    window.setAppearance(look.as_deref());
                    shoot(
                        &window,
                        &Path::new(folder).join(format!("macos-{file}-{name}.png")),
                    );
                }
            }
        }
        ["time"] => time(mtm),
        ["show", name, page @ ..] => {
            let surface = Surface::ALL
                .into_iter()
                .find(|surface| surface.name().replace(' ', "-") == *name)
                .expect("the name of a surface");
            app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
            let window = window(mtm, surface, page.first().copied());
            window.center();
            window.makeKeyAndOrderFront(None);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            app.run();
        }
        _ => eprintln!("shoot FOLDER | time | show SURFACE [PAGE]"),
    }
}
