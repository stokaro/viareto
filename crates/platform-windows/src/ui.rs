//! Small helpers for the controls of WinUI.

use std::cell::RefCell;
use std::collections::HashMap;

use viareto_ui_model::{Key, Signal, Tone};
use windows_core::{HSTRING, IInspectable, InRef, Interface, Result, RuntimeType};

use crate::native::Local;
use crate::native::winui::*;
use crate::shell::report;

/// Says what went wrong while the shell drew something. A window that lacks a
/// part is still better than none.
pub fn failed(result: Result<()>) {
    if let Err(error) = result {
        report(Signal::Failed(error.message()));
    }
}

/// A handler that keeps what only the thread of the windows may touch. WinUI
/// calls its handlers there. It runs only for an event that has both values.
pub fn handler<A, B>(
    work: impl Fn(&A, &B) -> Result<()> + 'static,
) -> impl Fn(InRef<'_, A>, InRef<'_, B>) + Send + Sync + 'static
where
    A: RuntimeType + 'static,
    B: RuntimeType + 'static,
{
    let work = Local::new(work);
    move |sender, event| {
        if let (Some(work), Ok(sender), Ok(event)) = (work.get(), sender.ok(), event.ok()) {
            failed(work(sender, event));
        }
    }
}

/// A handler for an event that brings nothing with it, such as the one of a
/// timer. [`handler`] never hears of these.
pub fn bare_handler<A, B>(
    work: impl Fn() -> Result<()> + 'static,
) -> impl Fn(InRef<'_, A>, InRef<'_, B>) + Send + Sync + 'static
where
    A: RuntimeType + 'static,
    B: RuntimeType + 'static,
{
    let work = Local::new(work);
    move |_, _| {
        if let Some(work) = work.get() {
            failed(work());
        }
    }
}

/// The handler stays as long as its control.
pub fn keep(event: Result<windows_core::EventRevoker>) -> Result<()> {
    event?.into_token();
    Ok(())
}

pub fn text(text: &str) -> HSTRING {
    HSTRING::from(text)
}

/// A text as the content of a control.
pub fn boxed(content: &str) -> Result<IInspectable> {
    PropertyValue::CreateString(&text(content))
}

const NAMESPACES: &str = "xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' \
    xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'";

/// An element from its description in XAML. Only there an element can take
/// the colors of the theme and change them with it.
pub fn xaml<T: Interface>(description: &str) -> Result<T> {
    let end = description.find([' ', '>', '/']);
    let (tag, rest) = description.split_at(end.unwrap_or(description.len()));
    XamlReader::Load(&text(&format!("{tag} {NAMESPACES}{rest}")))?.cast()
}

/// Something that the theme of WinUI has by this name.
pub fn resource<T: Interface>(name: &str) -> Result<T> {
    let resources = Application::Current()?.Resources()?;
    resources.Lookup(&boxed(name)?)?.cast()
}

/// How much larger than usual the user wants texts, from 1 to 2.25. WinUI
/// makes the texts larger by itself, and the lengths around them are ours.
pub fn text_scale() -> f64 {
    let scale = UISettings::new().and_then(|settings| settings.TextScaleFactor());
    scale.unwrap_or(1.0).clamp(1.0, 2.25)
}

/// The way a text looks, by its place in a window.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Look {
    Body,
    Strong,
    Caption,
    Title,
    /// With fixed widths.
    Code,
}

/// The fonts for code: the one of Windows 11, and the one of Windows 10.
pub const CODE_FONTS: &str = "Cascadia Mono, Consolas";

thread_local! {
    static STYLES: RefCell<HashMap<(Look, u8), Style>> = RefCell::default();
}

fn style(look: Look, tone: Tone) -> Result<Style> {
    let (number, brush) = match tone {
        Tone::Plain => (0, "TextFillColorPrimaryBrush"),
        Tone::Secondary | Tone::Info => (1, "TextFillColorSecondaryBrush"),
        Tone::Success => (2, "SystemFillColorSuccessBrush"),
        Tone::Warning => (3, "SystemFillColorCautionBrush"),
        Tone::Error => (4, "SystemFillColorCriticalBrush"),
    };
    colored(look, number, brush)
}

/// A look with a color, by the number of the color.
fn colored(look: Look, number: u8, brush: &str) -> Result<Style> {
    if let Some(style) = STYLES.with_borrow(|styles| styles.get(&(look, number)).cloned()) {
        return Ok(style);
    }
    let (base, font) = match look {
        Look::Body => ("BodyTextBlockStyle", String::new()),
        Look::Strong => ("BodyStrongTextBlockStyle", String::new()),
        Look::Caption => ("CaptionTextBlockStyle", String::new()),
        Look::Title => ("TitleTextBlockStyle", String::new()),
        Look::Code => (
            "BodyTextBlockStyle",
            format!("<Setter Property='FontFamily' Value='{CODE_FONTS}'/>"),
        ),
    };
    let style: Style = xaml(&format!(
        "<Style TargetType='TextBlock' BasedOn='{{StaticResource {base}}}'>\
         <Setter Property='Foreground' Value='{{ThemeResource {brush}}}'/>{font}</Style>"
    ))?;
    STYLES.with_borrow_mut(|styles| styles.insert((look, number), style.clone()));
    Ok(style)
}

/// A text to read. It takes more lines when it has to.
pub fn label(content: &str, look: Look, tone: Tone) -> Result<TextBlock> {
    let block = TextBlock::new()?;
    set_look(&block, look, tone)?;
    block.SetText(&text(content))?;
    Ok(block)
}

pub fn set_look(block: &TextBlock, look: Look, tone: Tone) -> Result<()> {
    block.SetStyle(&style(look, tone)?)
}

/// The same for a text on a button in the color of the user.
pub fn set_on_accent(block: &TextBlock, look: Look, is_remark: bool) -> Result<()> {
    let (number, brush) = if is_remark {
        (6, "TextOnAccentFillColorSecondaryBrush")
    } else {
        (5, "TextOnAccentFillColorPrimaryBrush")
    };
    block.SetStyle(&colored(look, number, brush)?)
}

/// Shows a text, or hides the block when there is none.
pub fn set_visible_text(block: &TextBlock, content: Option<&str>) -> Result<()> {
    let content = content.unwrap_or_default();
    block.SetText(&text(content))?;
    show(block, !content.is_empty())
}

pub fn show(element: &impl Interface, is_visible: bool) -> Result<()> {
    let element: UIElement = element.cast()?;
    let wanted = match is_visible {
        true => Visibility::Visible,
        false => Visibility::Collapsed,
    };
    if element.Visibility()? != wanted {
        element.SetVisibility(wanted)?;
    }
    Ok(())
}

/// Gives an element the key of its control, by which the shell and the tests
/// find it.
pub fn mark(element: &impl Interface, key: &Key) -> Result<()> {
    let element: DependencyObject = element.cast()?;
    AutomationProperties::SetAutomationId(&element, &text(key.as_str()))
}

pub fn key_of(element: &impl Interface) -> Option<Key> {
    let element: DependencyObject = element.cast().ok()?;
    let id = AutomationProperties::GetAutomationId(&element).ok()?;
    (!id.is_empty()).then(|| Key::new(id.to_string_lossy()))
}

/// What a screen reader says about a control.
pub fn name(element: &impl Interface, label: &str) -> Result<()> {
    let element: DependencyObject = element.cast()?;
    AutomationProperties::SetName(&element, &text(label))
}

/// What a screen reader says after the name and the state, such as the help
/// below an option.
pub fn describe(element: &impl Interface, words: &str) -> Result<()> {
    let element: DependencyObject = element.cast()?;
    AutomationProperties::SetFullDescription(&element, &text(words))
}

pub fn tooltip(element: &impl Interface, label: &str) -> Result<()> {
    let element: DependencyObject = element.cast()?;
    ToolTipService::SetToolTip(&element, &boxed(label)?)
}

/// Whether the keyboard is in this element or in a part of it.
pub fn has_focus(element: &impl Interface) -> bool {
    let is_inside = || -> Result<bool> {
        let element: UIElement = element.cast()?;
        let focus = FocusManager::GetFocusedElementWithRoot(&element.XamlRoot()?)?;
        let own: DependencyObject = element.cast()?;
        let mut at: DependencyObject = focus.cast()?;
        loop {
            if at == own {
                return Ok(true);
            }
            at = VisualTreeHelper::GetParent(&at)?;
        }
    };
    is_inside().unwrap_or(false)
}

/// Brings the elements into this order. What stays is not taken out, so it
/// keeps the keyboard and the place on the screen.
pub fn arrange(children: &UIElementCollection, wanted: &[UIElement]) -> Result<()> {
    for at in (0..children.Size()?).rev() {
        if !wanted.contains(&children.GetAt(at)?) {
            children.RemoveAt(at)?;
        }
    }
    for (at, element) in (0..).zip(wanted) {
        if at < children.Size()? && children.GetAt(at)? == *element {
            continue;
        }
        let mut there = 0;
        if children.IndexOf(element, &mut there)? {
            children.RemoveAt(there)?;
        }
        children.InsertAt(at, element)?;
    }
    Ok(())
}
