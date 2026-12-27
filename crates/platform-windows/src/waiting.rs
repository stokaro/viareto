//! The list of the waiting links in the picker: a check box for each, one for
//! all of them, and the buttons below. It stays the same list while links
//! come and go, so that neither the place in it nor the focus is lost.

use viareto_ui_model::{Key, Spot, Surface, Tone, Waiting, WaitingLink};
use windows_core::{IInspectable, Interface, Result};

use crate::field::Buttons;
use crate::native::winui::*;
use crate::ui::{
    Look, arrange, handler, has_focus, keep, label, mark, name, set_visible_text, text, text_scale,
    tooltip, xaml,
};

/// So many links show at once. The half says that there are more.
const MOST: f64 = 6.5;
/// So many always show, on the smallest screen too.
const LEAST: f64 = 2.0;
/// The names of the buttons that fit next to each other, in characters.
const IN_ROW: usize = 64;

struct Line {
    key: Key,
    row: Grid,
    check: CheckBox,
    detail: TextBlock,
}

pub struct Links {
    pub view: StackPanel,
    all: CheckBox,
    title: TextBlock,
    scroll: ScrollViewer,
    rows: StackPanel,
    lines: Vec<Line>,
    buttons: Buttons,
}

impl Links {
    /// `turn` gets the key of a check box that the user has pressed.
    pub fn new(surface: Surface, turn: fn(&Key), width: f64) -> Result<Links> {
        let view = StackPanel::new()?;
        view.SetSpacing(4.0)?;
        view.SetWidth(width)?;
        let above: Border = xaml(
            "<Border Height='1' Margin='0,2,0,0' \
             Background='{ThemeResource DividerStrokeColorDefaultBrush}'/>",
        )?;
        let title = label("", Look::Body, Tone::Plain)?;
        let all = check_box(&title, turn)?;
        all.SetIsThreeState(true)?;
        let rows = StackPanel::new()?;
        let scroll: ScrollViewer = xaml(
            "<ScrollViewer HorizontalScrollMode='Disabled' HorizontalScrollBarVisibility='Disabled' \
             VerticalScrollBarVisibility='Auto' IsTabStop='False'/>",
        )?;
        scroll.SetContent(&rows)?;
        let mut buttons = Buttons::new(surface)?;
        buttons.room = IN_ROW;
        let children = view.Children()?;
        children.Append(&above)?;
        children.Append(&all)?;
        children.Append(&scroll)?;
        children.Append(&buttons.holder)?;
        Ok(Links {
            view,
            all,
            title,
            scroll,
            rows,
            lines: Vec::new(),
            buttons,
        })
    }

    pub fn update(&mut self, waiting: &Waiting, turn: fn(&Key)) -> Result<()> {
        self.lines
            .retain(|line| waiting.links.iter().any(|link| link.check.key == line.key));
        for link in &waiting.links {
            if !self.lines.iter().any(|line| line.key == link.check.key) {
                self.lines.push(Line::new(link, turn)?);
            }
        }
        // New links are always the last ones.
        for (line, link) in self.lines.iter().zip(&waiting.links) {
            line.update(link)?;
        }
        let rows = self.lines.iter().map(|line| line.row.cast());
        arrange(&self.rows.Children()?, &rows.collect::<Result<Vec<_>>>()?)?;
        self.title.SetText(&text(&waiting.all.label))?;
        mark(&self.all, &waiting.all.key)?;
        name(&self.all, &waiting.all.label)?;
        set(&self.all, waiting.all.on)?;
        self.buttons.set(&waiting.buttons)
    }

    /// Makes the list shorter by this much than it would be, as far as it can
    /// be. The lines have a height only once the window has been measured.
    pub fn shrink(&self, by: f64) -> Result<()> {
        let count = self.lines.len().max(1) as f64;
        let line = f64::from(self.rows.DesiredSize()?.Height) / count;
        let height = count.min(MOST) * line;
        self.scroll.SetMaxHeight((height - by).max(LEAST * line))
    }

    /// Where the keyboard is, if it is in the list.
    pub fn focused(&self) -> Option<Spot> {
        if has_focus(&self.all) {
            return Some(Spot::Check(0));
        }
        let line = self.lines.iter().position(|line| has_focus(&line.check));
        if let Some(line) = line {
            return Some(Spot::Check(line + 1));
        }
        let button = self.buttons.all().position(has_focus);
        button.map(Spot::Button)
    }

    pub fn control(&self, spot: Spot) -> Result<Option<Control>> {
        Ok(match spot {
            Spot::Entry(_) | Spot::Filter | Spot::Link | Spot::Always => None,
            Spot::Check(0) => Some(self.all.cast()?),
            Spot::Check(at) => match self.lines.get(at - 1) {
                Some(line) => Some(line.check.cast()?),
                None => None,
            },
            Spot::Button(at) => match self.buttons.all().nth(at) {
                Some(button) => Some(button.cast()?),
                None => None,
            },
        })
    }

    /// The check box with this key.
    pub fn check(&self, key: &Key) -> Option<&CheckBox> {
        let mut lines = self.lines.iter();
        let line = lines.find(|line| line.key == *key);
        line.map(|line| &line.check).or(Some(&self.all))
    }
}

impl Line {
    fn new(link: &WaitingLink, turn: fn(&Key)) -> Result<Line> {
        let row: Grid = xaml(
            "<Grid ColumnSpacing='12' Margin='0,0,14,0'><Grid.ColumnDefinitions>\
             <ColumnDefinition Width='*'/><ColumnDefinition Width='Auto'/>\
             </Grid.ColumnDefinitions></Grid>",
        )?;
        let title = label(&link.check.label, Look::Body, Tone::Plain)?;
        title.SetTextWrapping(TextWrapping::NoWrap)?;
        title.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
        let check = check_box(&title, turn)?;
        tooltip(&check, &link.check.label)?;
        mark(&check, &link.check.key)?;
        let detail = label("", Look::Caption, Tone::Secondary)?;
        detail.SetTextWrapping(TextWrapping::NoWrap)?;
        detail.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
        detail.SetMaxWidth(210.0 * text_scale())?;
        detail.SetVerticalAlignment(VerticalAlignment::Center)?;
        // The check box says it.
        let hidden = AccessibilityView::Raw;
        AutomationProperties::SetAccessibilityView(&detail.cast::<DependencyObject>()?, hidden)?;
        Grid::SetColumn(&detail, 1)?;
        row.Children()?.Append(&check)?;
        row.Children()?.Append(&detail)?;
        Ok(Line {
            key: link.check.key.clone(),
            row,
            check,
            detail,
        })
    }

    fn update(&self, link: &WaitingLink) -> Result<()> {
        set_visible_text(&self.detail, Some(&link.detail))?;
        name(
            &self.check,
            &format!("{}, {}", link.check.label, link.detail),
        )?;
        set(&self.check, link.check.on)
    }
}

/// Shows whether it is checked. `None` stands for some.
pub fn set(check: &CheckBox, on: Option<bool>) -> Result<()> {
    check.SetIsChecked(on)
}

/// `turn` gets the key of the check box when the user presses it.
pub fn check_box(title: &impl Interface, turn: fn(&Key)) -> Result<CheckBox> {
    let check: CheckBox = xaml(
        "<CheckBox MinWidth='0' HorizontalAlignment='Stretch' HorizontalContentAlignment='Left'/>",
    )?;
    check.SetContent(&title.cast::<IInspectable>()?)?;
    keep(check.Click(handler(
        move |sender: &IInspectable, _: &RoutedEventArgs| {
            if let Some(key) = crate::ui::key_of(sender) {
                turn(&key);
            }
            Ok(())
        },
    )))?;
    Ok(check)
}
