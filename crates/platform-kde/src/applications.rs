//! The desktop entries of this session. GIO reads the same installed apps
//! and profile pictures as in the other Linux shell. It needs no GTK.

use std::path::Path;

use gio::prelude::*;
use gio_unix::DesktopAppInfo;
use serde_json::{Value, json};

pub(crate) fn list() -> Vec<Value> {
    let mut apps: Vec<_> = gio::AppInfo::all()
        .into_iter()
        .filter(gio::prelude::AppInfoExt::should_show)
        .filter_map(|app| {
            let entry = app.downcast_ref::<DesktopAppInfo>()?;
            let path = entry.filename()?;
            let label = app.display_name();
            let text = path.to_str().filter(|_| path.is_absolute())?;
            Some((
                label.to_lowercase(),
                json!({
                    "label": label.as_str(), "path": text,
                    "icon": picture(entry),
                }),
            ))
        })
        .collect();
    apps.sort_by(|a, b| a.0.cmp(&b.0));
    apps.into_iter().map(|(_, item)| item).collect()
}

const FALLBACK: &str = "application-x-executable";

/// Give Kirigami a theme name or a file URL that we made from an absolute
/// file name. Never let it interpret a desktop entry as an arbitrary URL.
fn theme(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

pub(crate) fn file(path: &Path) -> String {
    if path.is_absolute()
        && !path.as_os_str().as_encoded_bytes().starts_with(b"//")
        && path.is_file()
    {
        gio::File::for_path(path).uri().to_string()
    } else {
        FALLBACK.to_owned()
    }
}

pub(crate) fn icon(path: &Path) -> String {
    if !path.as_os_str().as_encoded_bytes().starts_with(b"//")
        && path.extension().is_some_and(|x| x == "desktop")
        && path.is_absolute()
        && path.is_file()
        && let Some(entry) = DesktopAppInfo::from_filename(path)
    {
        return picture(&entry);
    }
    FALLBACK.to_owned()
}

fn picture(entry: &DesktopAppInfo) -> String {
    if let Some(icon) = entry.icon() {
        if let Some(image) = icon.downcast_ref::<gio::FileIcon>()
            && let Some(path) = image.file().path()
        {
            return file(&path);
        }
        if let Some(themed) = icon.downcast_ref::<gio::ThemedIcon>()
            && let Some(name) = themed.names().iter().find(|name| theme(name))
        {
            return name.to_string();
        }
    }
    FALLBACK.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_picture_or_a_theme_name_can_reach_an_icon() {
        assert!(theme("org.kde.dolphin"));
        for url in [
            "https://example.test/a",
            ":/icon",
            "../foo",
            "file:///tmp/icon",
            "",
        ] {
            assert!(!theme(url));
            assert_eq!(icon(Path::new(url)), FALLBACK);
        }
        assert_eq!(file(Path::new("relative/path")), FALLBACK);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(file(&source).starts_with("file:///"));
    }
}
