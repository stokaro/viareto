//! Layout checks for General. Use real application frames and change only
//! the displayed words. The languages in the menu keep their own names.

use viareto_ui_model::{Content, Control, Frame};

pub fn sample(mut frame: Frame, rtl: bool) -> Frame {
    frame.is_rtl = rtl;
    let Content::Form(form) = &mut frame.content else {
        panic!("settings must be a form");
    };
    assert_eq!(form.page.as_str(), "general");
    let write = |text: &mut String| {
        let (long, arabic) = words(text);
        // Count characters, independent of how many bytes the script uses.
        assert!(
            5 * long.chars().count() >= 7 * text.chars().count(),
            "{text}"
        );
        *text = if rtl { arabic } else { long }.to_owned();
    };
    write(&mut form.title);
    if let Some(search) = &mut form.search {
        write(&mut search.label);
        write(&mut search.empty);
    }
    for page in &mut form.pages {
        write(&mut page.label);
        if page.key != form.page {
            continue;
        }
        for section in &mut page.sections {
            section.title.iter_mut().for_each(write);
            section.note.iter_mut().for_each(write);
            for row in &mut section.rows {
                write(&mut row.label);
                row.help.iter_mut().for_each(write);
                row.problem.iter_mut().for_each(write);
                match &mut row.control {
                    Control::Switch(_) => {}
                    Control::Choice { options, .. } => {
                        for option in options {
                            if row.key.as_str() != "language" || option.key.as_str() == "system" {
                                write(&mut option.label);
                            }
                        }
                    }
                    Control::Note {
                        text,
                        spoken,
                        buttons,
                        ..
                    } => {
                        write(text);
                        spoken.iter_mut().for_each(write);
                        for button in buttons {
                            write(&mut button.label);
                        }
                    }
                    _ => panic!("missing layout example for {}", row.key),
                }
            }
        }
    }
    frame
}

fn words(english: &str) -> (&'static str, &'static str) {
    match english {
        "Settings" => ("App Settings", "الإعدادات"),
        "General" => ("Basic Setup", "عام"),
        "Browsers" => ("Web Browsers", "المتصفحات"),
        "Picker" => ("App Picker", "الاختيار"),
        "Links" => ("Web Links", "الروابط"),
        "Apps" => ("All Apps", "التطبيقات"),
        "Rules" => ("My Rules", "القواعد"),
        "Modes" => ("My Modes", "الأوضاع"),
        "Shortcuts" => ("Keyboard Keys", "الاختصارات"),
        "Diagnostics" => ("Diagnostic Tools", "التشخيص"),
        "Advanced" => ("More Options", "خيارات متقدمة"),
        "Find a setting" => ("Search all settings…", "البحث في الإعدادات"),
        "No setting has these words" => (
            "No settings match the words you entered",
            "لا توجد إعدادات تطابق هذه الكلمات",
        ),
        "Warning" => ("Please note", "تحذير"),
        "Viareto is not the default browser" => (
            "Viareto is not your default browser for web links",
            "المتصفح الافتراضي ليس Viareto",
        ),
        "Make Default…" => ("Use as Web Browser…", "تعيين كمتصفح افتراضي…"),
        "Warn when another app becomes the default browser" => (
            "Let me know if another application replaces Viareto as my default browser",
            "تنبيهي عند تغيير المتصفح الافتراضي إلى تطبيق آخر",
        ),
        "Shows one notice and marks the icon. Viareto never changes the default browser by itself." => {
            (
                "Viareto sends one notification and adds a mark to its icon. Only you can change your default browser back to Viareto in the system settings.",
                "يرسل التطبيق إشعارًا واحدًا ويضع علامة على الأيقونة. لا يغيّر Viareto المتصفح الافتراضي من تلقاء نفسه.",
            )
        }
        "Language" => ("App Language", "اللغة"),
        "System Default" => ("Follow System Choice", "لغة النظام"),
        "Start at login" => ("Launch when I sign in", "التشغيل عند تسجيل الدخول"),
        "The first link then opens without a delay." => (
            "The first link you click after signing in will open right away.",
            "يفتح الرابط الأول عندئذ دون تأخير.",
        ),
        "Icon in the menu bar" => ("Icon in the desktop menu bar", "أيقونة شريط القوائم"),
        "Icon in the notification area" => (
            "Viareto icon in the notification area on the taskbar",
            "أيقونة منطقة الإعلام",
        ),
        "Icon in the panel" => ("Icon on the desktop panel", "أيقونة اللوحة"),
        "Outline" => ("Line Drawing", "مخطط"),
        "Filled" => ("Solid Shape", "مصمتة"),
        "Icon of the primary browser" => (
            "Use the icon of the primary web browser",
            "أيقونة المتصفح الرئيسي",
        ),
        "Show the icon" => ("Show the Viareto icon", "إظهار الأيقونة"),
        "Without the icon, start Viareto again to open the settings. The icon comes back when there is a problem." => {
            (
                "If you hide the icon, launch Viareto a second time to open its settings. The icon will appear again whenever a problem with the app needs your attention.",
                "إذا أخفيت الأيقونة، فشغّل Viareto مرة أخرى لفتح الإعدادات. تظهر الأيقونة مجددًا عند حدوث مشكلة.",
            )
        }
        "Say where a link went" => ("Tell me where each link opened", "إخباري بمكان فتح الرابط"),
        "Shows a notice after the link has opened. The menu has the last links in any case." => (
            "Receive a notification once a browser or an app opens a link. The menu always lists the most recently opened links.",
            "يظهر إشعار بعد فتح الرابط. تعرض القائمة أحدث الروابط في جميع الأحوال.",
        ),
        "Never" => ("No Alerts", "أبدًا"),
        "When something failed" => ("Only when something went wrong", "عند حدوث خطأ"),
        "When a rule opened it" => ("Whenever a rule opened the link", "عندما تفتحه قاعدة"),
        "Every time" => ("For every link", "في كل مرة"),
        "Show the whole address of a link" => (
            "Display the complete address of each web link",
            "إظهار عنوان الرابط بالكامل",
        ),
        "Otherwise a notice and the menu name only the site, because others may see the screen." => {
            (
                "When this is off, the menu and notifications show only the website name to keep the full address private on shared screens.",
                "عند إيقاف هذا الخيار، لا يظهر في الإشعار والقائمة سوى اسم الموقع لأن آخرين قد يرون الشاشة.",
            )
        }
        "Viareto is not the default browser, so the links that you click do not come to it. macOS asks you to confirm a change." => {
            (
                "The web links that you click currently go to another application because Viareto is not set as your default web browser. On macOS, you will be asked to confirm your new choice of browser.",
                "تنتقل الروابط التي تنقر عليها إلى تطبيق آخر لأن Viareto ليس المتصفح الافتراضي. يطلب منك macOS تأكيد التغيير.",
            )
        }
        "Viareto is not the default browser, so the links that you click do not come to it. Windows lets you change it in Settings." => {
            (
                "The web links that you click currently go to another application because Viareto is not set as your default web browser. To make this change on Windows, open the system settings for default apps.",
                "تنتقل الروابط التي تنقر عليها إلى تطبيق آخر لأن Viareto ليس المتصفح الافتراضي. يمكنك تغيير المتصفح في إعدادات Windows.",
            )
        }
        "Viareto is not the default browser, so the links that you click do not come to it. One press changes it." => {
            (
                "The web links that you click currently go to another application because Viareto is not set as your default web browser. Press the button below to make this change.",
                "تنتقل الروابط التي تنقر عليها إلى تطبيق آخر لأن Viareto ليس المتصفح الافتراضي. يمكنك تغييره بضغطة واحدة.",
            )
        }
        _ => panic!("missing layout example for {english}"),
    }
}

#[test]
fn the_layout_examples_keep_the_controls_of_general() {
    use viareto_core::feature::Platform;
    use viareto_ui_model::{Change, Key, audit};

    fn controls(frame: &Frame) -> Vec<(Key, Vec<Change>)> {
        let form = super::form(frame);
        let page = form.pages.iter().find(|p| p.key == form.page).unwrap();
        let rows = page.sections.iter().flat_map(|section| &section.rows);
        rows.map(|row| {
            let changes = match &row.control {
                Control::Choice { options, .. } => options
                    .iter()
                    .map(|option| Change::Chosen(option.key.clone()))
                    .collect(),
                Control::Switch(on) => vec![Change::Switched(!on)],
                Control::Note { buttons, .. } => {
                    return (buttons[0].key.clone(), vec![Change::Pressed(Vec::new())]);
                }
                _ => panic!("a control on the General page"),
            };
            (row.key.clone(), changes)
        })
        .collect()
    }

    for platform in Platform::ALL {
        let (original, _) = super::translated_windows(platform, "en");
        let actions = controls(&original);
        for rtl in [false, true] {
            let frame = sample(original.clone(), rtl);
            assert_eq!(frame.is_rtl, rtl);
            assert_eq!(frame.serial, original.serial);
            assert_eq!(controls(&frame), actions);
            assert_eq!(audit(&frame), [], "{platform:?}");
        }
    }
}
