//! The line of the picker with the link: what the user has to know about it,
//! and the link itself or a field in which they change it. The button beside
//! it shows the link as a code in a `Flyout`.

use std::cell::RefCell;
use std::rc::Rc;

use viareto_ui_model::{Change, Code, Icon, Picker, Surface, Tone};
use windows_core::{IInspectable, Interface, Result};

use crate::images;
use crate::native::draw::{self, Pixels};
use crate::native::winui::*;
use crate::shell::change;
use crate::ui::{
    Look, describe, handler, has_focus, keep, key_of, label, mark, name, set_visible_text,
    show as set_visible, text, text_scale, tooltip, xaml,
};

/// About how wide a code is.
const WIDE: usize = 240;

pub struct LinkLine {
    pub view: Grid,
    /// Holds the symbol, which is another one for each kind of link.
    sign: Border,
    word: TextBlock,
    link: TextBlock,
    pub field: TextBox,
    /// What the application knows of the text.
    known: Rc<RefCell<String>>,
}

impl LinkLine {
    pub fn new(surface: Surface) -> Result<LinkLine> {
        let view: Grid = xaml(
            "<Grid ColumnSpacing='6'><Grid.ColumnDefinitions><ColumnDefinition Width='Auto'/>\
             <ColumnDefinition Width='Auto'/><ColumnDefinition Width='*'/>\
             </Grid.ColumnDefinitions></Grid>",
        )?;
        let words = |column: i32| -> Result<TextBlock> {
            let block = label("", Look::Caption, Tone::Secondary)?;
            block.SetTextWrapping(TextWrapping::NoWrap)?;
            block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
            block.SetVerticalAlignment(VerticalAlignment::Center)?;
            Grid::SetColumn(&block, column)?;
            Ok(block)
        };
        let sign = Border::new()?;
        sign.SetVerticalAlignment(VerticalAlignment::Center)?;
        let (word, link) = (words(1)?, words(2)?);
        let field = TextBox::new()?;
        field.SetTextWrapping(TextWrapping::NoWrap)?;
        // An address is no prose.
        field.SetIsSpellCheckEnabled(false)?;
        field.SetIsTextPredictionEnabled(false)?;
        Grid::SetColumn(&field, 2)?;
        let known: Rc<RefCell<String>> = Rc::default();
        let there = known.clone();
        keep(field.TextChanged(handler(
            move |field: &IInspectable, _: &TextChangedEventArgs| {
                let field: TextBox = field.cast()?;
                let now = field.Text()?.to_string_lossy();
                if there.replace(now.clone()) != now
                    && let Some(key) = key_of(&field)
                {
                    change(surface, &key, Change::Typed(now));
                }
                Ok(())
            },
        )))?;
        let children = view.Children()?;
        children.Append(&sign)?;
        children.Append(&word)?;
        children.Append(&link)?;
        children.Append(&field)?;
        Ok(LinkLine {
            view,
            sign,
            word,
            link,
            field,
            known,
        })
    }

    /// Shows the line for this question. What the user has typed can be newer
    /// than the text, so only a new field gets it. `width` is what a long link
    /// may take.
    pub fn fill(&self, picker: &Picker, before: Option<&Picker>, width: f64) -> Result<()> {
        set_visible(&self.view, picker.has_link_line())?;
        set_visible(&self.sign, picker.sign.is_some())?;
        let sign = picker.sign.as_ref();
        set_visible_text(&self.word, sign.map(|sign| sign.text.as_str()))?;
        if let Some(sign) = sign {
            // The word says it.
            let icon = Icon::Symbol(sign.symbol);
            self.sign.SetChild(&images::picture(&icon, None, 16.0)?)?;
        }
        self.link
            .SetText(&text(picker.link_text().unwrap_or_default()))?;
        if let Some(link) = &picker.link {
            tooltip(&self.link, link)?;
        }
        set_visible(&self.link, picker.edit.is_none() && picker.link.is_some())?;
        set_visible(&self.field, picker.edit.is_some())?;
        // The field takes the whole line, and a long link no more than that.
        self.view.SetMaxWidth(match picker.edit {
            Some(_) => f64::INFINITY,
            None => width,
        })?;
        self.view.SetHorizontalAlignment(match picker.edit {
            Some(_) => HorizontalAlignment::Stretch,
            None => HorizontalAlignment::Center,
        })?;
        let Some(edit) = &picker.edit else {
            return Ok(());
        };
        describe(&self.field, edit.problem.as_deref().unwrap_or_default())?;
        if before.is_some_and(|before| before.edit.is_some()) {
            return Ok(());
        }
        // A long address moves in the field and does not make it wider.
        self.field.SetMaxWidth(width.max(width * text_scale()))?;
        mark(&self.field, &edit.key)?;
        name(&self.field, &edit.label)?;
        self.known.replace(edit.text.clone());
        self.field.SetText(&text(&edit.text))
    }

    pub fn is_edited(&self) -> bool {
        has_focus(&self.field)
    }

    /// Puts the keyboard into the field, behind its text.
    pub fn enter(field: &TextBox) -> Result<()> {
        field.UpdateLayout()?;
        field.Focus(FocusState::Keyboard)?;
        let end = i32::try_from(field.Text()?.len()).unwrap_or_default();
        field.Select(end, 0)
    }
}

/// The picture of a code. It is black on white in every theme, because a
/// camera needs that. A point of it is a pixel of the screen, so no square is
/// blurred.
fn picture(code: &Code, scale: f64) -> Result<Image> {
    let square = (code.square(WIDE) as f64 * scale).round().max(1.0);
    let (side, points) = code.points(square as usize);
    let bytes = points.into_iter().flat_map(|dark| {
        let ink = if dark { 0 } else { u8::MAX };
        [ink, ink, ink, u8::MAX]
    });
    let pixels = Pixels {
        side: u32::try_from(side).unwrap_or(u32::MAX),
        bytes: bytes.collect(),
    };
    let image = Image::new()?;
    image.SetSource(&draw::bitmap(&pixels)?)?;
    let width = side as f64 / scale;
    image.SetWidth(width)?;
    image.SetHeight(width)?;
    name(&image, &code.text)?;
    Ok(image)
}

/// Shows the code beside the button, until the user clicks elsewhere or
/// presses Escape.
pub fn show_code(code: &Code, beside: &FrameworkElement) -> Result<FlyoutBase> {
    let scale = beside.XamlRoot()?.RasterizationScale()?;
    let image = picture(code, scale)?;
    let words = label(&code.text, Look::Caption, Tone::Secondary)?;
    words.SetTextWrapping(TextWrapping::NoWrap)?;
    words.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
    words.SetHorizontalAlignment(HorizontalAlignment::Center)?;
    words.SetMaxWidth(image.Width()?)?;
    tooltip(&words, &code.text)?;
    // The picture says it.
    let raw = AccessibilityView::Raw;
    AutomationProperties::SetAccessibilityView(&words.cast::<DependencyObject>()?, raw)?;
    // The window of the picker is smaller than the code.
    let flyout: Flyout = xaml("<Flyout ShouldConstrainToRootBounds='False' Placement='Bottom'/>")?;
    let whole = StackPanel::new()?;
    whole.SetSpacing(8.0)?;
    whole.Children()?.Append(&image)?;
    whole.Children()?.Append(&words)?;
    flyout.SetContent(&whole)?;
    let flyout: FlyoutBase = flyout.cast()?;
    flyout.ShowAt(beside)?;
    Ok(flyout)
}

/// The words for a screen reader and the width of the picture, while the code
/// is open.
#[cfg(feature = "probe")]
pub fn read_code(code: &FlyoutBase) -> Result<Option<(String, f64)>> {
    if !code.IsOpen()? {
        return Ok(None);
    }
    let whole: StackPanel = code.cast::<Flyout>()?.Content()?.cast()?;
    let image: Image = whole.Children()?.GetAt(0)?.cast()?;
    let words = AutomationProperties::GetName(&image.cast::<DependencyObject>()?)?;
    Ok(Some((words.to_string_lossy(), image.ActualWidth()?)))
}
