//! Reads and uses the windows the way a person does, for the tests. They are
//! on the screen meanwhile. The tests run on a thread of their own, because
//! the windows have the first one.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use viareto_ui_model::{Shell as _, Signal, Surface};
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_EditControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId,
    UIA_TextControlTypeId, UIA_TitleBarControlTypeId,
};

use crate::native::hand::{self, Detail, Reader, Seen, Way};
use crate::native::tray as bar;
use crate::native::win32;
use crate::native::winui::ListView;
use crate::shell::{self, on_main};
use crate::ui::key_of;
use crate::{WindowsShell, run};

pub use crate::native::hand::{
    click_right, held, hold, keys, let_go, let_go_of_all, point, press as press_pointer, release,
    write,
};

/// Windows looks for the files of WinUI beside the program, and Cargo puts
/// a test into a folder of its own. So the test runs again where the files
/// are.
fn beside_the_files(name: &str) -> Option<ExitCode> {
    let own = std::env::current_exe().expect("a program has a path");
    let Some(folder) = option_env!("VIARETO_PROGRAMS") else {
        panic!("run cargo xtask windows-runtime before the build");
    };
    let there = Path::new(folder).join(name);
    if own.file_name() == there.file_name() {
        return None;
    }
    std::fs::copy(&own, &there).expect("the folder can be written to");
    let status = Command::new(&there)
        .args(std::env::args_os().skip(1))
        .status()
        .expect("the test starts");
    let code = u8::try_from(status.code().unwrap_or(1)).unwrap_or(1);
    Some(ExitCode::from(code))
}

/// Run a native window test beside the WinUI runtime. Both the shell and
/// the application put the work on a second thread and free the first for WinUI.
pub fn run_tests(name: &str, work: fn(mpsc::Receiver<Signal>) -> usize) -> ExitCode {
    // Nobody wants windows on their screen because of a test.
    if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
        println!("skipped: set VIARETO_TEST_SCREEN to use the screen of this machine");
        return ExitCode::SUCCESS;
    }
    if let Some(code) = beside_the_files(name) {
        return code;
    }
    let (sender, signals) = mpsc::channel();
    // The windows have this thread, so the cases need another one.
    let cases = std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| work(signals));
        WindowsShell.quit();
        result.unwrap_or(1)
    });
    let result = run(move |signal| {
        let _ = sender.send(signal);
    });
    result.expect("WinUI starts");
    match cases.join() {
        Ok(0) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

/// Lets Axe.Windows look at the windows that are open now, if the tests
/// know where it is, and says what it found. `cargo xtask gui-capture`
/// looks for these lines.
pub fn audit(name: &str) {
    let Some(axe) = std::env::var_os("VIARETO_AXE") else {
        return;
    };
    let folder = Path::new(&axe).with_file_name("found");
    let output = Command::new(&axe)
        .args(["--processid", &std::process::id().to_string()])
        .args(["--scanid", name, "--verbosity", "verbose"])
        .arg("--outputdirectory")
        .arg(&folder)
        .output()
        .expect("Axe.Windows starts");
    if output.status.success() {
        return;
    }
    println!("Axe.Windows, {name}: {}", output.status);
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if !line.trim().is_empty() {
            println!("Axe.Windows, {name}: {line}");
        }
    }
}

pub struct Probe {
    reader: Reader,
    strangers: RefCell<Strangers>,
}

/// The windows of other programs that had the keyboard so far.
#[derive(Default)]
struct Strangers {
    known: HashSet<u64>,
    newcomer: Option<String>,
}

/// The title of the window of another program that has the keyboard.
pub fn stranger() -> Option<String> {
    hand::stranger().map(|(_, title)| title)
}

/// Runs the closure on the thread of the windows and waits for its answer.
fn ask<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (answers, answer) = mpsc::channel();
    on_main(move || {
        let _ = answers.send(work());
    });
    answer
        .recv_timeout(Duration::from_secs(20))
        .expect("the windows answer")
}

fn go_to(list: &ListView, wanted: &str) -> windows_core::Result<bool> {
    let items = list.Items()?;
    for at in 0..items.Size()? {
        let line = items.GetAt(at)?;
        if key_of(&line).is_some_and(|key| key.as_str() == wanted) {
            list.ScrollIntoView(&line)?;
            return Ok(true);
        }
    }
    Ok(false)
}

impl Probe {
    /// On the thread that will use it.
    pub fn new() -> Probe {
        Probe {
            reader: Reader::new().expect("the system can read windows"),
            strangers: RefCell::default(),
        }
    }

    /// Lets the shell work.
    pub fn wait(&self, duration: Duration) {
        ask(|| ());
        let end = Instant::now() + duration;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            self.watch();
            std::thread::sleep(left.min(Duration::from_millis(10)));
        }
        ask(|| ());
    }

    fn watch(&self) {
        if let Some((window, title)) = hand::stranger().filter(|(window, _)| *window != 0) {
            let mut strangers = self.strangers.borrow_mut();
            if strangers.known.insert(window) {
                strangers.newcomer = Some(title);
            }
        }
    }

    /// The title of a window of another program that has had the keyboard
    /// since the last call, and never before. It can be gone by now.
    pub fn newcomer(&self) -> Option<String> {
        self.watch();
        self.strangers.borrow_mut().newcomer.take()
    }

    fn handle(&self, surface: Surface) -> Option<u64> {
        ask(move || {
            let window = shell::with(|state| {
                if let Some(panel) = &state.picker
                    && surface == Surface::Picker
                {
                    return panel.frame.as_ref().map(|_| panel.window.clone());
                }
                let mut windows = state.windows.iter();
                let window = windows.find(|window| window.frame.surface == surface)?;
                Some(window.window.clone())
            })?;
            Some(window.AppWindow().ok()?.Id().ok()?.Value)
        })
    }

    fn window(&self, surface: Surface) -> Option<Seen> {
        self.reader.window(self.handle(surface)?).ok()
    }

    pub fn is_open(&self, surface: Surface) -> bool {
        self.handle(surface).is_some()
    }

    fn find(&self, surface: Surface, key: &str) -> Option<Seen> {
        self.reader.find(&self.window(surface)?, key)
    }

    pub fn has(&self, surface: Surface, key: &str) -> bool {
        self.find(surface, key).is_some()
    }

    /// What a screen reader says about the control after its state.
    pub fn description(&self, surface: Surface, key: &str) -> Option<String> {
        self.reader.description(&self.find(surface, key)?)
    }

    /// The title of the window, and a line for each text and control.
    pub fn read(&self, surface: Surface) -> (String, Vec<String>) {
        let mut lines = Vec::new();
        let Some(window) = self.window(surface) else {
            return (String::new(), lines);
        };
        self.lines(&window, &mut lines);
        (window.name, lines)
    }

    fn lines(&self, of: &Seen, lines: &mut Vec<String>) {
        for seen in self.reader.children(of) {
            if seen.kind == UIA_TitleBarControlTypeId {
                continue;
            }
            let off = if seen.is_enabled { "" } else { " (off)" };
            let name = &seen.name;
            let line = match seen.kind {
                _ if seen.is_on().is_some() => {
                    let mark = if seen.is_on() == Some(true) { 'x' } else { ' ' };
                    Some(format!("[{mark}] {name}{off}"))
                }
                kind if kind == UIA_ButtonControlTypeId || kind == UIA_HyperlinkControlTypeId => {
                    Some(format!("<{name}>{off}"))
                }
                kind if kind == UIA_EditControlTypeId || kind == UIA_ComboBoxControlTypeId => {
                    let value = seen.value().unwrap_or_default();
                    Some(format!("{name} = {value}{off}"))
                }
                kind if kind == UIA_TextControlTypeId => Some(name.clone()),
                _ => None,
            };
            if let Some(line) = line {
                lines.push(line);
                continue;
            }
            if seen.kind == UIA_ListItemControlTypeId && seen.is_selected() {
                lines.push(">".to_owned());
            }
            self.lines(&seen, lines);
        }
    }

    /// Presses a button, a page of the navigation, a switch or a line. `false`
    /// when it is not there or is disabled.
    pub fn press(&self, surface: Surface, key: &str) -> bool {
        self.find(surface, key)
            .is_some_and(|seen| Self::use_it(&seen))
    }

    fn use_it(seen: &Seen) -> bool {
        let ways = [Way::Toggle, Way::Press, Way::Select, Way::Open];
        seen.is_enabled && ways.into_iter().any(|way| seen.act(way).is_ok())
    }

    pub fn focus(&self, surface: Surface, key: &str) -> bool {
        let seen = self.find(surface, key);
        seen.is_some_and(|seen| seen.focus().is_ok())
    }

    /// The key of the control with the keyboard.
    pub fn focused(&self) -> Option<String> {
        Some(self.reader.focused()?.key)
    }

    /// The key of the entry that the picker marks as the one for Return.
    pub fn marked(&self) -> Option<String> {
        let marked = ask(|| shell::with(|state| state.picker.as_ref()?.marked()));
        marked.map(|key| key.to_string())
    }

    /// What a screen reader says for the code beside the picker, and how wide
    /// its picture is.
    pub fn code(&self) -> Option<(String, f64)> {
        ask(|| {
            let code = shell::with(|state| state.picker.as_ref()?.code().cloned())?;
            crate::link::read_code(&code).ok().flatten()
        })
    }

    /// The text in a field.
    pub fn written(&self, surface: Surface, key: &str) -> Option<String> {
        self.find(surface, key)?.value()
    }

    /// Opens a choice and takes the option with this name.
    pub fn select(&self, surface: Surface, key: &str, option: &str) -> bool {
        let Some(choice) = self.find(surface, key) else {
            return false;
        };
        if choice.act(Way::Open).is_err() {
            return false;
        }
        self.wait(Duration::from_millis(300));
        self.anywhere(|seen| seen.kind == UIA_ListItemControlTypeId && seen.name == option)
            .is_some_and(|line| line.act(Way::Select).is_ok())
    }

    /// Opens the lists of a field for a time. The button is a part of it.
    pub fn open_time(&self, surface: Surface, key: &str) -> bool {
        let Some(field) = self.find(surface, key) else {
            return false;
        };
        let parts = std::iter::once(field.clone()).chain(self.reader.children(&field));
        parts
            .into_iter()
            .any(|part| part.focus().is_ok() && part.act(Way::Press).is_ok())
    }

    /// The hour selected in the open flyout. The field behind it still
    /// shows the old time until the user accepts the selection.
    pub fn selected_hour(&self) -> Option<String> {
        self.time_flyout().map(|(_, hour)| hour)
    }

    fn time_flyout(&self) -> Option<(Seen, String)> {
        self.reader.windows().ok()?.into_iter().find_map(|window| {
            let list = self.reader.find(&window, "HourLoopingSelector")?;
            if !list.is_enabled {
                return None;
            }
            Some((window, list.value()?))
        })
    }

    /// Wait for both controls in the same live flyout. An hour can be
    /// selected while its confirmation button is still disabled. Only
    /// reading is repeatable: Invoke may dismiss the flyout immediately.
    pub fn accept_time(&self, expected: u8) -> Result<(), String> {
        let ready = || {
            let (window, hour) = self.time_flyout().ok_or("no active hour selector")?;
            if hour.parse::<u8>().ok() != Some(expected) {
                return Err(format!("expected {expected}, found {hour:?}"));
            }
            let button = self
                .reader
                .find(&window, "AcceptButton")
                .ok_or("missing AcceptButton")?;
            if button.kind != UIA_ButtonControlTypeId || !button.is_enabled {
                return Err(format!(
                    "AcceptButton type {:?}, enabled {}",
                    button.kind, button.is_enabled
                ));
            }
            if stranger().is_some() {
                return Err("the flyout lost the keyboard".to_owned());
            }
            Ok(button)
        };
        let start = Instant::now();
        loop {
            match ready() {
                Ok(button) => {
                    return button
                        .act(Way::Press)
                        .map_err(|why| format!("AcceptButton Invoke failed: {why:?}"));
                }
                Err(reason) if start.elapsed() >= Duration::from_secs(5) => return Err(reason),
                Err(_) => self.wait(Duration::from_millis(100)),
            }
        }
    }

    /// The first element of all windows for which this is so. A menu and a
    /// list of options need a moment to open.
    fn anywhere(&self, is_it: impl Fn(&Seen) -> bool) -> Option<Seen> {
        self.soon(|| self.now(&is_it))
    }

    fn now(&self, is_it: impl Fn(&Seen) -> bool) -> Option<Seen> {
        let mut waiting = self.reader.windows().ok()?;
        while let Some(seen) = waiting.pop() {
            if is_it(&seen) {
                return Some(seen);
            }
            waiting.extend(self.reader.children(&seen));
        }
        None
    }

    /// Looks again until there is something, for five seconds at most.
    fn soon<T>(&self, look: impl FnMut() -> Option<T>) -> Option<T> {
        self.within(Duration::from_secs(5), look)
    }

    fn within<T>(&self, limit: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let start = Instant::now();
        loop {
            let seen = look();
            let left = limit.saturating_sub(start.elapsed());
            if seen.is_some() || left.is_zero() {
                return seen;
            }
            self.wait(left.min(Duration::from_millis(100)));
        }
    }

    /// Opens the menu of a line in a list.
    pub fn open_menu(&self, surface: Surface, line: &str) -> bool {
        let is_open = self.press(surface, &format!("{line}/menu"));
        self.wait(Duration::from_millis(300));
        is_open
    }

    /// Waits until a window with this title is on the screen, or until it has
    /// gone. Says whether that has happened. The first panel for files of a
    /// machine can take many seconds.
    pub fn sees(&self, title: &str, shown: bool) -> bool {
        let look = || (hand::is_shown(title) == shown).then_some(());
        self.within(Duration::from_secs(20), look).is_some()
    }

    /// The names in the menu that is open.
    pub fn menu(&self) -> Vec<String> {
        let names = self.soon(|| Some(self.commands()).filter(|names| !names.is_empty()));
        names.unwrap_or_default()
    }

    fn commands(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut waiting = self.reader.windows().unwrap_or_default();
        waiting.reverse();
        while let Some(seen) = waiting.pop() {
            if seen.kind == UIA_MenuItemControlTypeId {
                names.push(seen.name);
                continue;
            }
            // It has the menu of the window.
            if seen.kind == UIA_TitleBarControlTypeId {
                continue;
            }
            let mut children = self.reader.children(&seen);
            children.reverse();
            waiting.extend(children);
        }
        names
    }

    /// Chooses an entry of the menu that is open.
    pub fn choose(&self, name: &str) -> bool {
        let entry =
            self.anywhere(|seen| seen.kind == UIA_MenuItemControlTypeId && seen.name == name);
        entry.is_some_and(|entry| Self::use_it(&entry))
    }

    fn ear(&self) -> Option<u64> {
        ask(|| shell::with(|state| state.tray.as_ref()?.ear))
    }

    /// Where the icon of the tray is. `None` without one.
    pub fn icon(&self) -> Option<(i32, i32)> {
        bar::middle(self.ear()?)
    }

    /// Clicks the icon, which can be among the hidden ones. The menu opens at
    /// this place.
    pub fn click_icon(&self, place: (i32, i32)) {
        bar::click(self.ear().expect("a tray"), place);
    }

    /// The task bar of Windows starts again and knows no icons.
    pub fn renew_bar(&self) {
        bar::renew(self.ear().expect("a tray"));
    }

    /// Another program asks this one to end.
    pub fn ask_to_end(&self) {
        bar::ask_to_end(self.ear().expect("a tray"));
    }

    /// The titles of the windows, with the ones that nobody sees.
    pub fn titles(&self) -> Vec<String> {
        let windows = self.reader.windows().unwrap_or_default();
        windows.into_iter().map(|window| window.name).collect()
    }

    /// Whether a menu is open.
    pub fn has_menu(&self) -> bool {
        !self.commands().is_empty()
    }

    /// Whether a window of the program has this text, for a message that
    /// belongs to none of the surfaces.
    pub fn has_text(&self, text: &str) -> bool {
        self.anywhere(|seen| seen.kind == UIA_TextControlTypeId && seen.name == text)
            .is_some()
    }

    /// Whether a button with this name is in any window now.
    pub fn has_button(&self, name: &str) -> bool {
        let is_it = |seen: &Seen| seen.kind == UIA_ButtonControlTypeId && seen.name == name;
        self.now(is_it).is_some()
    }

    /// Presses a button in any window by its name.
    pub fn press_named(&self, name: &str) -> bool {
        let button =
            self.anywhere(|seen| seen.kind == UIA_ButtonControlTypeId && seen.name == name);
        button.is_some_and(|button| Self::use_it(&button))
    }

    /// Presses a button of a dialog by its name.
    pub fn answer(&self, surface: Surface, name: &str) -> bool {
        let Some(window) = self.window(surface) else {
            return false;
        };
        let mut waiting = vec![window];
        while let Some(seen) = waiting.pop() {
            if seen.kind == UIA_ButtonControlTypeId && seen.name == name {
                return Self::use_it(&seen);
            }
            waiting.extend(self.reader.children(&seen));
        }
        false
    }

    /// Scrolls a list to one of its lines and gives it the keyboard.
    pub fn go_to_line(&self, surface: Surface, line: &str) -> bool {
        let wanted = line.to_owned();
        let is_there = ask(move || {
            let list = shell::with(|state| {
                let mut windows = state.windows.iter();
                let window = windows.find(|window| window.frame.surface == surface)?;
                Some(window.view.as_ref()?.list.clone())
            });
            list.is_some_and(|list| go_to(&list, &wanted).unwrap_or(false))
        });
        is_there
            && self
                .soon(|| self.focus(surface, line).then_some(()))
                .is_some()
    }

    /// Where a text of the window is.
    pub fn bounds_of_text(&self, surface: Surface, text: &str) -> Option<[i32; 4]> {
        let mut waiting = vec![self.window(surface)?];
        while let Some(seen) = waiting.pop() {
            if seen.kind == UIA_TextControlTypeId && seen.name == text {
                return Some(seen.bounds());
            }
            waiting.extend(self.reader.children(&seen));
        }
        None
    }

    /// Left, top, right and bottom on the screen.
    pub fn bounds(&self, surface: Surface, key: &str) -> Option<[i32; 4]> {
        Some(self.find(surface, key)?.bounds())
    }

    pub fn frame(&self, surface: Surface) -> Option<[i32; 4]> {
        hand::frame(self.handle(surface)?).ok()
    }

    /// The part of the screen for windows, where the pointer is.
    pub fn area(&self) -> (i32, i32, i32, i32, f64) {
        let area = win32::area_at(win32::pointer());
        (area.left, area.top, area.right, area.bottom, area.scale)
    }

    /// Gives the window a size, in points of the usual scale.
    pub fn resize(&self, surface: Surface, width: f64, height: f64) {
        let Some(handle) = self.handle(surface) else {
            return;
        };
        ask(move || {
            let window = shell::with(|state| {
                let mut windows = state.windows.iter();
                let window = windows.find(|window| window.frame.surface == surface)?;
                Some(window.window.clone())
            });
            let scale = win32::area_of(handle).scale;
            let size = crate::native::winui::SizeInt32 {
                Width: (width * scale) as i32,
                Height: (height * scale) as i32,
            };
            if let Some(frame) = window.and_then(|window| window.AppWindow().ok()) {
                let _ = frame.Resize(size);
            }
        });
        self.wait(Duration::from_millis(200));
    }

    /// Writes a picture of the whole screen.
    pub fn screen(&self, file: &Path) {
        let (left, top, right, bottom, _) = self.area();
        hand::picture([left, top, right, bottom], file, None, &[]).expect("the picture is written");
    }

    /// Writes a picture of a window, with what stands in front of it.
    pub fn picture(&self, surface: Surface, file: &Path) {
        self.picture_with(surface, [0, 0], file);
    }

    /// The window with this much of the screen beside it on the left, and
    /// below it.
    pub fn picture_with(&self, surface: Surface, extra: [i32; 2], file: &Path) {
        self.capture(surface, extra, &[], file);
    }

    /// The two long suggestion titles have to be on the screen as well as
    /// in the automation tree. No input is repeated while waiting for paint.
    pub fn picture_of_search(&self, titles: [&str; 2], file: &Path) {
        let parts = titles.map(|title| (Detail::Title, title));
        self.capture(Surface::Settings, [0, 0], &parts, file);
    }

    /// The browser list in the store sample shows three checked switches.
    pub fn picture_of_browsers(&self, keys: [&str; 3], file: &Path) {
        let parts = keys.map(|key| (Detail::Switch, key));
        self.capture(Surface::Settings, [0, 0], &parts, file);
    }

    fn capture(
        &self,
        surface: Surface,
        [beside, below]: [i32; 2],
        parts: &[(Detail, &str)],
        file: &Path,
    ) {
        let start = Instant::now();
        let mut attempts = 0;
        let mut size = (0, 0);
        let mut bounds = Vec::new();
        let mut last = None;
        let saved = self.soon(|| {
            attempts += 1;
            let [left, top, right, bottom] = self.frame(surface).expect("the window is there");
            size = (right - left, bottom - top);
            bounds.clear();
            last = None;
            for &(kind, wanted) in parts {
                let seen = match kind {
                    Detail::Title => {
                        self.now(|seen| seen.kind == UIA_TextControlTypeId && seen.name == wanted)?
                    }
                    Detail::Switch => self
                        .find(surface, wanted)
                        .filter(|control| control.is_enabled && control.is_on() == Some(true))?,
                };
                bounds.push((kind, seen.bounds()));
            }
            let frame = [left - beside, top, right, bottom + below];
            let outcome = hand::picture(frame, file, Some([beside, below]), &bounds)
                .expect("the picture is taken");
            last = Some(outcome);
            (outcome == hand::Capture::Written).then_some(())
        });
        if attempts > 1 || saved.is_none() {
            eprintln!(
                "{} after {attempts} observations in {:?}, size {size:?}, bounds {bounds:?}, last {last:?}",
                surface.name(),
                start.elapsed()
            );
        }
        assert!(
            saved.is_some(),
            "{} did not paint the expected content for {}",
            surface.name(),
            file.display()
        );
    }
}

impl Default for Probe {
    fn default() -> Probe {
        Probe::new()
    }
}
