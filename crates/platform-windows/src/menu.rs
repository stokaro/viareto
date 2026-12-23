//! Menus with icons and check marks.

use viareto_ui_model::{Entry, Surface};
use windows_core::{IInspectable, Interface, Result};

use crate::images;
use crate::keys;
use crate::native::winui::*;
use crate::shell;
use crate::ui::{handler, keep, mark, text};

/// The size of an icon. WinUI makes a larger one smaller.
const ICON: f64 = 16.0;

/// An entry that the shell itself has something to do for.
pub struct Extra {
    pub label: String,
    pub enabled: bool,
    pub run: Box<dyn Fn()>,
}

/// Fills a menu.
pub fn fill(
    items: &windows_collections::IVector<MenuFlyoutItemBase>,
    surface: Surface,
    entries: &[Entry],
) -> Result<()> {
    for (at, entry) in entries.iter().enumerate() {
        let item: MenuFlyoutItemBase = match entry {
            Entry::Command(command) => {
                let item: MenuFlyoutItem = match command.checked {
                    Some(checked) => {
                        let item = ToggleMenuFlyoutItem::new()?;
                        item.SetIsChecked(checked)?;
                        item.cast()?
                    }
                    None => MenuFlyoutItem::new()?,
                };
                item.SetText(&text(&command.label))?;
                if let Some(icon) = &command.icon {
                    item.SetIcon(&images::icon(icon, command.badge.as_ref(), ICON)?)?;
                }
                if let Some(shortcut) = &command.shortcut {
                    item.SetKeyboardAcceleratorTextOverride(&text(&keys::written(shortcut)))?;
                }
                item.SetIsEnabled(command.enabled)?;
                mark(&item, &command.key)?;
                let key = command.key.clone();
                keep(
                    item.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                        shell::press(surface, &key);
                        Ok(())
                    })),
                )?;
                item.cast()?
            }
            Entry::Submenu(submenu) => {
                let item = MenuFlyoutSubItem::new()?;
                item.SetText(&text(&submenu.label))?;
                if let Some(icon) = &submenu.icon {
                    item.SetIcon(&images::icon(icon, None, ICON)?)?;
                }
                item.SetIsEnabled(submenu.enabled)?;
                fill(&item.Items()?, surface, &submenu.entries)?;
                item.cast()?
            }
            Entry::Heading(label) => {
                // WinUI has no title in a menu. An entry that cannot be
                // chosen stands in for it.
                let item = MenuFlyoutItem::new()?;
                item.SetText(&text(label))?;
                item.SetIsEnabled(false)?;
                item.cast()?
            }
            // A line at the edge of a menu separates nothing.
            Entry::Separator if at == 0 || at + 1 == entries.len() => continue,
            Entry::Separator => MenuFlyoutSeparator::new()?.cast()?,
        };
        items.Append(&item)?;
    }
    Ok(())
}

/// A menu with the entries of the application and those of the shell.
pub fn menu(surface: Surface, entries: &[Entry], extras: Vec<Extra>) -> Result<MenuFlyout> {
    let menu = MenuFlyout::new()?;
    let items = menu.Items()?;
    fill(&items, surface, entries)?;
    if !entries.is_empty() && !extras.is_empty() {
        items.Append(&MenuFlyoutSeparator::new()?)?;
    }
    for extra in extras {
        let item = MenuFlyoutItem::new()?;
        item.SetText(&text(&extra.label))?;
        item.SetIsEnabled(extra.enabled)?;
        let run = extra.run;
        keep(
            item.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                run();
                Ok(())
            })),
        )?;
        items.Append(&item)?;
    }
    Ok(menu)
}
