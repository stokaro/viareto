//! The notices of Windows, which the user sees beside the windows.
//!
//! Windows shows them for an app that it knows by a name in the registry,
//! which is part of Viareto's registration as a browser. A press comes to this
//! process as long as it runs, so the notices go when it ends.

use viareto_ui_model::{Key, Notice, Signal};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastActivatedEventArgs, ToastFailedEventArgs, ToastNotification,
    ToastNotificationManager, ToastNotifier,
};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows_core::{HSTRING, IInspectable, Interface as _, Ref, Result, h};

use crate::shell::{on_main, report, with};
use crate::ui::failed;

/// The name of the application for Windows. The registration has it too, see
/// `crates/system/windows/registration.json`.
const APP: &HSTRING = h!("Stokaro.Viareto");
const GROUP: &HSTRING = h!("viareto");

/// A text in the description of a notice.
fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            // XML has no way to write the others.
            letter if letter.is_control() && letter != '\n' => {}
            letter => escaped.push(letter),
        }
    }
    escaped
}

/// The notice as Windows wants it. What the user presses comes back as the
/// text of `launch` or of `arguments`.
fn describe(notice: &Notice) -> String {
    let buttons = notice.buttons.iter().map(|button| {
        format!(
            "<action content=\"{}\" arguments=\"{}\"/>",
            escaped(&button.label),
            escaped(button.key.as_str())
        )
    });
    format!(
        "<toast launch=\"\"><visual><binding template=\"ToastGeneric\"><text>{}</text>\
         <text>{}</text></binding></visual><actions>{}</actions></toast>",
        escaped(&notice.title),
        escaped(&notice.text),
        buttons.collect::<String>()
    )
}

/// Why Windows shows no notices, if it says so.
fn refusal(setting: NotificationSetting) -> Option<&'static str> {
    Some(match setting {
        NotificationSetting::DisabledForApplication => {
            "Windows does not show the notices of Viareto. You can allow them in Settings, under \
             System, Notifications."
        }
        NotificationSetting::DisabledForUser => {
            "Windows shows no notices of any app. You can allow them in Settings, under System, \
             Notifications."
        }
        NotificationSetting::DisabledByGroupPolicy => {
            "The administrator of this computer has turned the notices off."
        }
        _ => return None,
    })
}

/// The way to the notices, when Windows shows them.
fn notifier() -> Result<std::result::Result<ToastNotifier, String>> {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(APP)?;
    let setting = match notifier.Setting() {
        // Windows has no setting for an app before its first notice.
        Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => NotificationSetting::Enabled,
        setting => setting?,
    };
    Ok(match refusal(setting) {
        Some(why) => Err(why.to_owned()),
        None => Ok(notifier),
    })
}

fn say(result: Result<std::result::Result<(), String>>) {
    report(Signal::Notices(result.unwrap_or_else(|error| {
        eprintln!("viareto: no notices: {error}");
        Err("Windows does not show the notices of Viareto.".to_owned())
    })));
}

pub fn ask() {
    say(notifier().map(|notifier| notifier.map(drop)));
}

pub fn show(notice: &Notice) {
    say(show_now(notice));
}

fn show_now(notice: &Notice) -> Result<std::result::Result<(), String>> {
    if std::env::var_os("VIARETO_ACTIVATOR").is_some() {
        let registered = crate::native::activator::register(|arguments| {
            eprintln!("activator: '{arguments}', in front: {}", crate::native::win32::in_front());
            let button = (!arguments.is_empty()).then(|| Key::new(arguments));
            on_main(move || report(Signal::Noticed { notice: "links".into(), button }));
        });
        eprintln!("registered: {registered:?}");
        std::mem::forget(registered);
    }
    let notifier = match notifier()? {
        Ok(notifier) => notifier,
        Err(why) => return Ok(Err(why)),
    };
    let description = XmlDocument::new()?;
    description.LoadXml(&HSTRING::from(describe(notice)))?;
    let toast = ToastNotification::CreateToastNotification(&description)?;
    toast.SetTag(&HSTRING::from(notice.key.as_str()))?;
    toast.SetGroup(GROUP)?;
    let key = notice.key.clone();
    toast.Activated(&TypedEventHandler::new(
        move |_: Ref<'_, ToastNotification>, event: Ref<'_, IInspectable>| {
            let event: ToastActivatedEventArgs = event.ok()?.cast()?;
            if std::env::var_os("VIARETO_ACTIVATOR").is_some() {
                eprintln!("event: '{}'", event.Arguments()?.to_string_lossy());
                return Ok(());
            }
            pressed(key.clone(), &event.Arguments()?.to_string_lossy());
            Ok(())
        },
    ))?;
    toast.Failed(&TypedEventHandler::new(
        |_: Ref<'_, ToastNotification>, event: Ref<'_, ToastFailedEventArgs>| {
            let error = event.ok()?.ErrorCode()?;
            on_main(move || say(Err(error.into())));
            Ok(())
        },
    ))?;
    notifier.Show(&toast)?;
    // The handlers go with the object.
    with(|state| {
        state.notices.retain(|(shown, _)| *shown != notice.key);
        state.notices.push((notice.key.clone(), toast));
    });
    Ok(Ok(()))
}

/// Windows says it on a thread of its own.
fn pressed(notice: Key, button: &str) {
    let button = (!button.is_empty()).then(|| Key::new(button));
    eprintln!("pressed, in front: {}", crate::native::win32::in_front());
    if let Ok(wait) = std::env::var("VIARETO_WAIT") {
        std::thread::sleep(std::time::Duration::from_millis(wait.parse().unwrap()));
        eprintln!("  waited {wait} ms, in front: {}", crate::native::win32::in_front());
    }
    on_main(move || {
        if std::env::var_os("VIARETO_INPUT").is_some() {
            crate::native::win32::touch();
        }
        with(|state| state.notices.retain(|(shown, _)| *shown != notice));
        report(Signal::Noticed { notice, button });
    });
}

pub fn withdraw(notice: &Key) {
    let is_shown = with(|state| {
        let before = state.notices.len();
        state.notices.retain(|(shown, _)| shown != notice);
        state.notices.len() < before
    });
    if is_shown {
        failed(remove(notice));
    }
}

fn remove(notice: &Key) -> Result<()> {
    let tag = HSTRING::from(notice.as_str());
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(&tag, GROUP, APP)
}

/// Nobody would hear a press after the end.
pub fn hide() {
    for (notice, _) in with(|state| std::mem::take(&mut state.notices)) {
        failed(remove(&notice));
    }
}

#[cfg(test)]
mod tests {
    use viareto_ui_model::Button;

    use super::*;

    #[test]
    fn a_notice_is_described() {
        let notice = Notice {
            key: "a".into(),
            title: "<Firefox> & others".to_owned(),
            text: "First\u{7}\nsecond".to_owned(),
            buttons: vec![Button::new("back", "Get \"Them\" Back")],
        };
        let description = describe(&notice);
        for part in [
            "<text>&lt;Firefox&gt; &amp; others</text>",
            "<text>First\nsecond</text>",
            "<action content=\"Get &quot;Them&quot; Back\" arguments=\"back\"/>",
        ] {
            assert!(description.contains(part), "{part}: {description}");
        }
        let document = XmlDocument::new().unwrap();
        document.LoadXml(&HSTRING::from(description)).unwrap();
    }
}
