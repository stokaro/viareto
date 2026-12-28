//! The notices of the desktop, which the user sees beside the windows, see
//! <https://specifications.freedesktop.org/notification/latest/>.
//!
//! The service that shows them is another program and may be missing. So
//! nothing waits for it, and what it says about that goes to the application.

use std::collections::{HashMap, VecDeque};

use crate::desktop_io::{self as gio, glib, prelude::*};
use viareto_ui_model::{Key, Notice, ShellProblem, Signal};

use crate::shell::{ID, report, with};

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

const CLOSE: &str = "CloseNotification";

/// What the desktop reports for a press on the notice itself.
const WHOLE: &str = "default";

/// What is to be done, one after the other: a second notice needs the number
/// that the service gave the first one.
#[derive(Debug)]
enum Task {
    Ask,
    Show(Notice),
    Withdraw(Key),
}

#[derive(Default)]
pub struct Notices {
    tasks: VecDeque<Task>,
    is_busy: bool,
    service: Option<Service>,
    /// The notices that the user may still see, by the numbers of the service.
    shown: Vec<(u32, Key)>,
    /// The token that lets a window come to the front. It comes before the
    /// press that it belongs to.
    token: Option<(u32, String)>,
}

/// The connection to the service. It hears the answers of the user as long as
/// it is there.
#[derive(Clone)]
struct Service {
    bus: gio::DBusConnection,
    has_buttons: bool,
    has_markup: bool,
    _heard: std::rc::Rc<[gio::SignalSubscription; 3]>,
}

pub fn ask() {
    begin(Task::Ask);
}

pub fn show(notice: Notice) {
    begin(Task::Show(notice));
}

pub fn withdraw(notice: Key) {
    begin(Task::Withdraw(notice));
}

fn begin(task: Task) {
    with(|state| state.notices.tasks.push_back(task));
    next();
}

fn next() {
    let task = with(|state| {
        let notices = &mut state.notices;
        let task = (!notices.is_busy).then(|| notices.tasks.pop_front())??;
        notices.is_busy = true;
        Some(task)
    });
    let Some(task) = task else { return };
    glib::spawn_future_local(async move {
        let can_fail = !matches!(task, Task::Withdraw(_));
        let result = work(task).await;
        with(|state| state.notices.is_busy = false);
        if can_fail {
            report(Signal::Notices(result.map_err(|error| {
                eprintln!("viareto: no notices: {error}");
                ShellProblem::NoDesktopNotices
            })));
        }
        next();
    });
}

async fn work(task: Task) -> Result<(), glib::Error> {
    let known = with(|state| state.notices.service.clone());
    let service = match known {
        Some(service) => service,
        // Nothing was shown, so there is nothing to take away.
        None if matches!(task, Task::Withdraw(_)) => return Ok(()),
        None => {
            let service = Service::connect().await?;
            with(|state| state.notices.service = Some(service.clone()));
            service
        }
    };
    match task {
        Task::Ask => {}
        Task::Show(notice) => {
            // The service can replace a notice, but Plasma then keeps the new
            // one in its list when the old one has left the screen.
            service.close(&notice.key).await;
            let answer = service.call("Notify", service.describe(&notice)).await;
            // Another service may have taken the place of the one from before.
            let answer = answer.inspect_err(|_| forget())?;
            let (new,): (u32,) = answer.get().unwrap_or_default();
            with(|state| state.notices.shown.push((new, notice.key)));
        }
        Task::Withdraw(key) => service.close(&key).await,
    }
    Ok(())
}

fn forget() {
    with(|state| state.notices.service = None);
}

/// Nobody would hear a press after the end.
pub fn hide() {
    let (service, shown) = with(|state| {
        let notices = &mut state.notices;
        notices.tasks.clear();
        (notices.service.take(), std::mem::take(&mut notices.shown))
    });
    let Some(service) = service.filter(|_| !shown.is_empty()) else {
        return;
    };
    for (number, _) in shown {
        let arguments = (number,).to_variant();
        // The answer comes too late for this program.
        service.bus.call(
            Some(SERVICE),
            PATH,
            SERVICE,
            CLOSE,
            Some(&arguments),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            -1,
            gio::Cancellable::NONE,
            |_| {},
        );
    }
    let _ = service.bus.flush_sync(gio::Cancellable::NONE);
}

/// Returns the notice with this number, which the user does not see any more.
fn gone(number: u32) -> Option<Key> {
    with(|state| {
        let shown = &mut state.notices.shown;
        let place = shown.iter().position(|(other, _)| *other == number)?;
        Some(shown.remove(place).1)
    })
}

impl Service {
    async fn connect() -> Result<Service, glib::Error> {
        let bus = gio::bus_get_future(gio::BusType::Session).await?;
        let hear = |signal: &str| {
            bus.subscribe_to_signal(
                Some(SERVICE),
                Some(SERVICE),
                Some(signal),
                Some(PATH),
                None,
                gio::DBusSignalFlags::NONE,
                |signal| heard(signal.signal_name, signal.parameters),
            )
        };
        let heard = ["ActivationToken", "ActionInvoked", "NotificationClosed"].map(hear);
        let mut service = Service {
            bus,
            has_buttons: false,
            has_markup: false,
            _heard: heard.into(),
        };
        // This starts the service, too.
        let answer = service.call("GetCapabilities", ().to_variant()).await?;
        let (able,): (Vec<String>,) = answer.get().unwrap_or_default();
        service.has_buttons = able.iter().any(|able| able == "actions");
        service.has_markup = able.iter().any(|able| able == "body-markup");
        Ok(service)
    }

    async fn call(
        &self,
        method: &str,
        arguments: glib::Variant,
    ) -> Result<glib::Variant, glib::Error> {
        let flags = gio::DBusCallFlags::NONE;
        self.bus
            .call_future(
                Some(SERVICE),
                PATH,
                SERVICE,
                method,
                Some(&arguments),
                None,
                flags,
                10_000,
            )
            .await
    }

    /// Takes the notice away, if the user may still see it.
    async fn close(&self, notice: &Key) {
        let number = with(|state| {
            let shown = &mut state.notices.shown;
            let place = shown.iter().position(|(_, key)| key == notice)?;
            Some(shown.remove(place).0)
        });
        if let Some(number) = number {
            let _ = self.call(CLOSE, (number,).to_variant()).await;
        }
    }

    /// The arguments of `Notify`.
    fn describe(&self, notice: &Notice) -> glib::Variant {
        let text = match self.has_markup {
            true => glib::markup_escape_text(&notice.text).to_string(),
            false => notice.text.clone(),
        };
        let mut actions = Vec::new();
        if self.has_buttons {
            // Some desktops show the words for a press on the notice itself.
            actions.extend([WHOLE, notice.action.as_str()]);
            let buttons = notice.buttons.iter();
            actions.extend(buttons.flat_map(|button| [button.key.as_str(), button.label.as_str()]));
        }
        // The entry gives the name and the icon, and the user finds the notices
        // of Viareto under it in the settings of the desktop.
        let hints = HashMap::from([("desktop-entry", ID.to_variant())]);
        let (replaced, usual_time) = (0_u32, -1);
        (
            "Viareto",
            replaced,
            ID,
            &notice.title,
            text,
            actions,
            hints,
            usual_time,
        )
            .to_variant()
    }
}

fn heard(signal: &str, values: &glib::Variant) {
    match signal {
        "ActivationToken" => {
            let token: Option<(u32, String)> = values.get();
            with(|state| state.notices.token = token);
        }
        "ActionInvoked" => {
            let Some((number, action)) = values.get::<(u32, String)>() else {
                return;
            };
            // Every program hears of the notices of all.
            let Some(notice) = gone(number) else { return };
            let token = with(|state| state.notices.token.take());
            let pressed = Signal::Noticed {
                notice,
                button: (action != WHOLE).then(|| Key::new(action)),
            };
            report(match token {
                Some((other, token)) if other == number => {
                    Signal::WithToken(token, Box::new(pressed))
                }
                _ => pressed,
            });
        }
        _ => {
            if let Some((number, _)) = values.get::<(u32, u32)>() {
                gone(number);
            }
        }
    }
}
