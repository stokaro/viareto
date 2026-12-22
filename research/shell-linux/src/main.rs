//! A prototype of the Linux shell for issue #2: GTK 4 and libadwaita, drawn
//! from the samples of `viareto-ui-model`.
//!
//! - `show SURFACE [PAGE] [dark]` opens one surface and prints its events.
//! - `time` measures how long the picker takes to be painted.

mod form;
mod picker;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;
use viareto_ui_model::{Action, Change, Content, Event, Key, Screen, Surface, samples};

thread_local! {
    /// The open surface. The controls report to it.
    static OPEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

/// Every control reports here.
pub fn used(key: &Key, change: Change) {
    OPEN.with_borrow(|open| {
        let Some(screen) = open else { return };
        let event = Event {
            surface: screen.frame().surface,
            serial: screen.frame().serial,
            action: Action::Used(key.clone(), change),
        };
        println!("{:?} -> {:?}", event.action, screen.check(&event));
    });
}

/// The sample, with six entries in the picker as issue #2 asks.
fn sample(surface: Surface) -> Content {
    let mut content = samples::content(surface);
    if let Content::Picker(picker) = &mut content {
        let two = picker.entries.clone();
        for (index, name) in ["Web", "Chrome", "Vivaldi", "Reader"].iter().enumerate() {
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

fn show(app: &adw::Application, name: &str, page: Option<&str>) {
    let surface = Surface::ALL
        .into_iter()
        .find(|surface| surface.name().replace(' ', "-") == name)
        .expect("the name of a surface");
    let mut content = sample(surface);
    if let (Content::Form(form), Some(page)) = (&mut content, page) {
        form.page = page.into();
    }
    match &content {
        Content::Form(form) => form::window(app, form).present(),
        Content::Picker(picker) => {
            let window = picker::window(app);
            picker::fill(&window, picker);
            window.present();
        }
        _ => panic!("the prototype does not draw {name}"),
    }
    OPEN.set(Screen::new(surface, content));
}

/// Shows the kept window again and again, and takes the time until the frame
/// clock says that the frame was painted.
fn time(app: &adw::Application) {
    let start = Instant::now();
    let window = picker::window(app);
    let times: Rc<RefCell<Vec<Duration>>> = Rc::default();
    let app = app.clone();
    println!("the window is built in {:?}", start.elapsed());
    let next = Rc::new(Cell::new(0));
    glib::timeout_add_local(Duration::from_millis(150), move || {
        if window.is_visible() {
            window.set_visible(false);
            return glib::ControlFlow::Continue;
        }
        if next.get() == 20 {
            let mut times = times.borrow().clone();
            println!("the first link: {:?}", times[0]);
            times.sort();
            println!(
                "median {:?}, slowest {:?}",
                times[times.len() / 2],
                times[times.len() - 1]
            );
            app.quit();
            return glib::ControlFlow::Break;
        }
        next.set(next.get() + 1);
        let start = Instant::now();
        let Content::Picker(description) = sample(Surface::Picker) else {
            unreachable!()
        };
        picker::fill(&window, &description);
        window.present();
        let clock = window
            .frame_clock()
            .expect("a visible window has a frame clock");
        let times = Rc::clone(&times);
        let done = Rc::new(RefCell::new(None));
        let handler = clock.connect_after_paint({
            let done = Rc::clone(&done);
            move |clock| {
                times.borrow_mut().push(start.elapsed());
                if let Some(handler) = done.take() {
                    clock.disconnect(handler);
                }
            }
        });
        done.replace(Some(handler));
        glib::ControlFlow::Continue
    });
}

fn main() -> glib::ExitCode {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let is_dark = words.last().is_some_and(|word| word == "dark");
    if is_dark {
        words.pop();
    }
    let app = adw::Application::builder()
        .application_id("com.stokaro.viareto.research")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        adw::StyleManager::default().set_color_scheme(if is_dark {
            adw::ColorScheme::ForceDark
        } else {
            adw::ColorScheme::ForceLight
        });
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["time"] => {
                std::mem::forget(app.hold());
                time(app);
            }
            ["show", name, page @ ..] => show(app, name, page.first().copied()),
            _ => eprintln!("show SURFACE [PAGE] [dark] | time"),
        }
    });
    app.run_with_args::<&str>(&[])
}
