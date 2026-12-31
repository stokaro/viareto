//! What stands in front of a window: a question, a sheet with rows, or the
//! panel for a file or an app.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use viareto_ui_model::{
    Action, Button, ButtonRole, Change, Dialog, FileDialog, FileUse, Key, Section, ShellProblem,
    Signal, Surface,
};
use windows_core::{Interface, Result};

use crate::field::{Buttons, Late};
use crate::form::Body;
use crate::native::files::{self, Panel, Stop, Use};
use crate::native::winui::*;
use crate::shell::{act, change, on_main, press, report, with};
use crate::ui::{Look, boxed, failed, handler, keep, label, resource, text, text_scale, xaml};

/// The place in front of a window. WinUI has room for one dialog there, and
/// refuses another one while the last goes away.
#[derive(Clone, Default)]
pub struct Stage {
    is_taken: Rc<Cell<bool>>,
    next: Rc<RefCell<Option<ContentDialog>>>,
}

impl Stage {
    /// Opens the dialog now, or when the one before it is gone. `root` is the
    /// content of the window.
    fn open(&self, dialog: &ContentDialog, root: &FrameworkElement) -> Result<()> {
        self.next.replace(Some(dialog.clone()));
        if self.is_taken.replace(true) {
            return Ok(());
        }
        if root.IsLoaded()? {
            return self.go_on(root);
        }
        // The window has just been made and has no place for a dialog yet.
        let (this, is_done) = (self.clone(), Cell::new(false));
        keep(root.Loaded(handler(
            move |root: &windows_core::IInspectable, _: &RoutedEventArgs| {
                match is_done.replace(true) {
                    false => this.go_on(&root.cast()?),
                    true => Ok(()),
                }
            },
        )))
    }

    /// Shows the dialog that waits, if there is one.
    fn go_on(&self, root: &FrameworkElement) -> Result<()> {
        let Some(dialog) = self.next.take() else {
            self.is_taken.set(false);
            return Ok(());
        };
        let show = || -> Result<()> {
            dialog.SetXamlRoot(&root.XamlRoot()?)?;
            fit(&dialog, root.ActualWidth()?)?;
            let (this, root) = (self.clone(), root.clone());
            keep(dialog.Closed(handler(
                move |_: &ContentDialog, _: &ContentDialogClosedEventArgs| this.go_on(&root),
            )))?;
            dialog.ShowAsync().map(drop)
        };
        let result = show();
        if result.is_err() {
            self.is_taken.set(false);
        }
        result
    }

    /// Takes the dialog away, also when it has not come yet.
    fn close(&self, dialog: &ContentDialog) -> Result<()> {
        if self.next.borrow().as_ref() == Some(dialog) {
            self.next.replace(None);
            return Ok(());
        }
        dialog.Hide()
    }
}

/// The dialog of a window.
pub struct Front {
    dialog: Dialog,
    drawn: Drawn,
    /// Tells the panels of one window apart.
    number: u64,
    /// The application is done with it, so it says nothing more.
    is_over: Rc<Cell<bool>>,
}

enum Drawn {
    Content(ContentDialog, Vec<Placed>, Option<Body>),
    File(Stop),
}

/// The three buttons that a dialog of Windows has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Place {
    Primary,
    Secondary,
    Close,
}

struct Placed {
    place: Place,
    button: Button,
}

/// Which button goes where. The rest does not fit and is above them.
fn places(buttons: &[Button]) -> (Vec<Placed>, Vec<Button>) {
    let mut others: Vec<&Button> = buttons.iter().collect();
    others.sort_by_key(|button| button.role != ButtonRole::Default);
    let mut free = vec![Place::Secondary, Place::Primary];
    let mut placed: Vec<Placed> = Vec::new();
    let mut rest = Vec::new();
    for button in others {
        let has_close = placed.iter().any(|placed| placed.place == Place::Close);
        let place = match button.role {
            ButtonRole::Cancel if !has_close => Some(Place::Close),
            _ => free.pop(),
        };
        match place {
            Some(place) => placed.push(Placed {
                place,
                button: button.clone(),
            }),
            None => rest.push(button.clone()),
        }
    }
    (placed, rest)
}

/// The button that the Enter key presses. One that destroys something never
/// is.
fn default(placed: &[Placed]) -> ContentDialogButton {
    let has = |role| placed.iter().any(|placed| placed.button.role == role);
    let place = |role| placed.iter().find(|placed| placed.button.role == role);
    let button = match place(ButtonRole::Default) {
        Some(placed) => Some(placed.place),
        None if has(ButtonRole::Destructive) && has(ButtonRole::Cancel) => Some(Place::Close),
        None => None,
    };
    match button {
        Some(Place::Primary) => ContentDialogButton::Primary,
        Some(Place::Secondary) => ContentDialogButton::Secondary,
        Some(Place::Close) => ContentDialogButton::Close,
        None => ContentDialogButton::None,
    }
}

fn set_enabled(dialog: &ContentDialog, placed: &Placed) -> Result<()> {
    match placed.place {
        Place::Primary => dialog.SetIsPrimaryButtonEnabled(placed.button.enabled),
        Place::Secondary => dialog.SetIsSecondaryButtonEnabled(placed.button.enabled),
        Place::Close => Ok(()),
    }
}

/// The width of the rows of a sheet, and what the dialog has around them.
const SHEET: f64 = 560.0;
const AROUND: f64 = 48.0;
/// The least and the greatest width that WinUI gives a dialog.
const LEAST: f64 = 320.0;
const MOST: f64 = 548.0;

/// Gives a dialog the widths for the size of the texts, as far as the window
/// has room.
fn fit(dialog: &ContentDialog, window: f64) -> Result<()> {
    let scale = text_scale();
    let width = |width: f64| (width * scale).min(window - AROUND);
    let sheet = dialog.Content()?.cast::<ScrollViewer>().ok();
    // The names of three buttons need more room than the text above them.
    let is_full = !dialog.SecondaryButtonText()?.is_empty() && scale > 1.0;
    let least = width(if is_full { MOST } else { LEAST });
    let most = width(if sheet.is_some() {
        SHEET + AROUND
    } else {
        MOST
    });
    if let Some(sheet) = sheet {
        sheet.SetWidth(most - AROUND)?;
    }
    let resources = dialog.Resources()?;
    for (name, width) in [
        ("ContentDialogMinWidth", least),
        ("ContentDialogMaxWidth", most),
    ] {
        resources.Insert(&boxed(name)?, &PropertyValue::CreateDouble(width)?)?;
    }
    Ok(())
}

/// A dialog that closes only when the application says so.
fn content(
    surface: Surface,
    title: &str,
    placed: &[Placed],
    is_over: &Rc<Cell<bool>>,
) -> Result<ContentDialog> {
    let dialog = ContentDialog::new()?;
    dialog.SetStyle(&resource::<Style>("DefaultContentDialogStyle")?)?;
    dialog.SetTitle(&boxed(title)?)?;
    for button in placed {
        let label = text(&button.button.label);
        let key = button.button.key.clone();
        let click = handler(
            move |_: &ContentDialog, event: &ContentDialogButtonClickEventArgs| {
                event.SetCancel(true)?;
                press(surface, &key);
                Ok(())
            },
        );
        match button.place {
            Place::Primary => {
                dialog.SetPrimaryButtonText(&label)?;
                keep(dialog.PrimaryButtonClick(click))?;
            }
            Place::Secondary => {
                dialog.SetSecondaryButtonText(&label)?;
                keep(dialog.SecondaryButtonClick(click))?;
            }
            Place::Close => {
                dialog.SetCloseButtonText(&label)?;
                keep(dialog.CloseButtonClick(click))?;
            }
        }
        set_enabled(&dialog, button)?;
    }
    dialog.SetDefaultButton(default(placed))?;
    let is_over = is_over.clone();
    keep(dialog.Closing(handler(
        move |_: &ContentDialog, event: &ContentDialogClosingEventArgs| {
            if !is_over.get() {
                event.SetCancel(true)?;
                act(surface, Action::Dismissed);
            }
            Ok(())
        },
    )))?;
    Ok(dialog)
}

/// The rows of a sheet, which scroll when there are many.
fn body(surface: Surface, sections: &[Section], late: &mut Late) -> Result<(ScrollViewer, Body)> {
    let mut body = Body::new(surface, None)?;
    body.set(sections, late)?;
    let scroll: ScrollViewer = xaml(
        "<ScrollViewer HorizontalScrollMode='Disabled' Padding='0,0,16,0' Margin='0,0,-16,0'/>",
    )?;
    scroll.SetContent(&body.panel)?;
    Ok((scroll, body))
}

fn panel(file: &FileDialog) -> Panel {
    let kinds = file
        .kinds
        .iter()
        .map(|kind| (kind.label.clone(), kind.extensions.clone()))
        .collect();
    let purpose = match &file.purpose {
        FileUse::Open => Use::Open,
        FileUse::Save { name } => Use::Save(name.clone()),
        FileUse::App => Use::App,
        FileUse::Folder { .. } => Use::Folder,
    };
    Panel {
        title: file.title.clone(),
        accept: file.accept.clone(),
        purpose,
        kinds,
    }
}

/// The user is done with the panel that has this number.
fn answered(surface: Surface, number: u64, key: &Key, answer: windows_core::Result<Files>) {
    let is_there = with(|state| {
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface);
        let front = window.and_then(|window| window.front.as_ref());
        front.is_some_and(|front| front.number == number && !front.is_over.get())
    });
    if !is_there {
        return;
    }
    match answer {
        Ok(Some(path)) => change(surface, key, Change::Files(vec![path.into()])),
        Ok(None) => act(surface, Action::Dismissed),
        Err(error) => {
            report(Signal::Failed(ShellProblem::System(error.message())));
            act(surface, Action::Dismissed);
        }
    }
}

type Files = Option<std::path::PathBuf>;

/// A dialog that has to open once the window is back in the state.
pub enum Opens {
    Content(ContentDialog),
    File(FileDialog, u64, Stop),
}

thread_local! {
    static NUMBER: Cell<u64> = const { Cell::new(0) };
}

impl Front {
    /// Brings what stands in front to what is wanted. Returns a dialog that
    /// has to open.
    pub fn change(
        front: &mut Option<Front>,
        stage: &Stage,
        surface: Surface,
        wanted: Option<&Dialog>,
        late: &mut Late,
    ) -> Result<Option<Opens>> {
        if let (Some(front), Some(wanted)) = (&mut *front, wanted)
            && front.stays_for(wanted, late)?
        {
            return Ok(None);
        }
        if let Some(old) = front.take() {
            failed(old.end(stage));
        }
        let Some(wanted) = wanted else {
            return Ok(None);
        };
        let (new, opens) = Front::new(surface, wanted.clone(), late)?;
        *front = Some(new);
        Ok(Some(opens))
    }

    fn new(surface: Surface, dialog: Dialog, late: &mut Late) -> Result<(Front, Opens)> {
        let is_over: Rc<Cell<bool>> = Rc::default();
        let number = NUMBER.replace(NUMBER.get() + 1);
        let (drawn, opens) = match &dialog {
            Dialog::Alert(alert) => {
                let (placed, rest) = places(&alert.buttons);
                let window = content(surface, &alert.title, &placed, &is_over)?;
                let inside = StackPanel::new()?;
                inside.SetSpacing(16.0)?;
                let message = label(&alert.text, Look::Body, viareto_ui_model::Tone::Plain)?;
                inside.Children()?.Append(&message)?;
                if !rest.is_empty() {
                    let mut buttons = Buttons::new(surface)?;
                    buttons.set(&rest)?;
                    inside.Children()?.Append(&buttons.holder)?;
                }
                window.SetContent(&inside)?;
                (
                    Drawn::Content(window.clone(), placed, None),
                    Opens::Content(window),
                )
            }
            Dialog::Sheet(sheet) => {
                let (placed, _) = places(&sheet.buttons);
                let window = content(surface, &sheet.title, &placed, &is_over)?;
                let (scroll, body) = body(surface, &sheet.sections, late)?;
                window.SetContent(&scroll)?;
                (
                    Drawn::Content(window.clone(), placed, Some(body)),
                    Opens::Content(window),
                )
            }
            Dialog::File(file) => {
                let stop = Stop::default();
                (
                    Drawn::File(stop.clone()),
                    Opens::File(file.clone(), number, stop),
                )
            }
        };
        let front = Front {
            dialog,
            drawn,
            number,
            is_over,
        };
        Ok((front, opens))
    }

    /// Whether this dialog can show what is wanted now.
    fn stays_for(&mut self, wanted: &Dialog, late: &mut Late) -> Result<bool> {
        if self.dialog == *wanted {
            return Ok(true);
        }
        let (Drawn::Content(window, placed, Some(body)), Dialog::Sheet(old), Dialog::Sheet(new)) =
            (&mut self.drawn, &self.dialog, wanted)
        else {
            return Ok(false);
        };
        let looks = |buttons: &[Button]| -> Vec<(Key, String, ButtonRole)> {
            let looks = |b: &Button| (b.key.clone(), b.label.clone(), b.role);
            buttons.iter().map(looks).collect()
        };
        if old.title != new.title || looks(&old.buttons) != looks(&new.buttons) {
            return Ok(false);
        }
        body.set(&new.sections, late)?;
        for placed in placed {
            if let Some(new) = new.buttons.iter().find(|new| new.key == placed.button.key) {
                placed.button = new.clone();
                set_enabled(window, placed)?;
            }
        }
        self.dialog = wanted.clone();
        Ok(true)
    }

    /// The application is done with it.
    pub fn end(self, stage: &Stage) -> Result<()> {
        self.is_over.set(true);
        match self.drawn {
            Drawn::Content(dialog, _, _) => stage.close(&dialog),
            Drawn::File(stop) => {
                stop.now();
                Ok(())
            }
        }
    }
}

impl Opens {
    /// Opens the dialog over a window with this content.
    pub fn begin(
        self,
        surface: Surface,
        stage: &Stage,
        root: &FrameworkElement,
        owner: u64,
    ) -> Result<()> {
        match self {
            Opens::Content(dialog) => stage.open(&dialog, root),
            Opens::File(file, number, stop) => {
                let key = file.key.clone();
                files::ask(panel(&file), owner, stop, move |answer| {
                    on_main(move || answered(surface, number, &key, answer));
                });
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(buttons: &[Button]) -> (Vec<(Place, String)>, usize) {
        let (placed, rest) = places(buttons);
        let placed = placed.iter();
        let placed = placed.map(|placed| (placed.place, placed.button.key.to_string()));
        (placed.collect(), rest.len())
    }

    #[test]
    fn a_question_has_its_way_out_at_the_end() {
        let save = Button::new("save", "Save").role(ButtonRole::Default);
        let cancel = Button::new("cancel", "Cancel").role(ButtonRole::Cancel);
        let discard = Button::new("discard", "Don't Save").role(ButtonRole::Destructive);
        let all = [cancel.clone(), discard.clone(), save.clone()];
        let wanted = vec![
            (Place::Primary, "save".to_owned()),
            (Place::Close, "cancel".to_owned()),
            (Place::Secondary, "discard".to_owned()),
        ];
        assert_eq!(placed(&all), (wanted, 0));
        assert_eq!(default(&places(&all).0), ContentDialogButton::Primary);
        let two = [discard, cancel];
        assert_eq!(default(&places(&two).0), ContentDialogButton::Close);
        let ok = [Button::new("ok", "OK").role(ButtonRole::Default)];
        assert_eq!(placed(&ok), (vec![(Place::Primary, "ok".to_owned())], 0));
    }

    #[test]
    fn no_button_is_lost() {
        let button = |key: &str| Button::new(key, key);
        let all = [button("a"), button("b"), button("c"), button("d")];
        let (placed, rest) = placed(&all);
        assert_eq!((placed.len(), rest), (2, 2));
    }
}
