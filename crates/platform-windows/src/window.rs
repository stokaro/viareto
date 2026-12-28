//! A window with rows, or with a list to read. Several pages have a navigation at the side, as in the
//! settings of Windows, and an editor has its buttons at the end.

use std::cell::Cell;
use std::rc::Rc;

use viareto_ui_model::{
    Action, Button, ButtonLook, ButtonRole, Change, Content, Extent, Form, Frame, Key, Page,
    ShellProblem, Signal, Surface,
};
use windows_core::{IInspectable, Interface, Result};

use crate::dialog::{Front, Opens, Stage};
use crate::field::{Buttons, IN_BAR, Late};
use crate::form::Body;
use crate::images;
use crate::native::winui::*;
use crate::native::{tray, win32};
use crate::picker;
use crate::search::Finder;
use crate::shell::{act, press, report, with};
use crate::table::{self, View};
use crate::ui::{
    boxed, failed, handler, keep, key_of, mark, name, show as show_part, text, text_scale, xaml,
};

pub const PROGRAM: &str = "Viareto";
/// The width of the navigation, and the most that it takes with large text.
const PANE: (f64, f64) = (240.0, 400.0);
/// The width that a page needs next to the navigation. With less the
/// navigation opens over the page.
const PAGE: f64 = 520.0;
/// The sizes of a window without and with a navigation: the least one, and
/// the one it opens with. An editor is as high as its rows.
const EDITOR: (f64, f64) = (500.0, 720.0);
const SETTINGS: (f64, f64) = (500.0, 1000.0);
const LEAST_HEIGHT: f64 = 320.0;
const HEIGHT: f64 = 720.0;

/// A window with its parts.
pub struct Window {
    pub frame: Frame,
    pub window: crate::native::winui::Window,
    root: Grid,
    bar: TitleBar,
    /// Scrolls the rows.
    scroll: ScrollViewer,
    navigation: Option<Navigation>,
    body: Option<Body>,
    pub view: Option<View>,
    /// The bar at the end with the buttons.
    end: Border,
    buttons: Buttons,
    pub front: Option<Front>,
    stage: Stage,
    /// The page and the row that the user chose in the search, until the page
    /// is there.
    wanted: Option<(Key, Key)>,
    /// The shell closes the window, and not the user.
    is_over: Rc<Cell<bool>>,
}

struct Navigation {
    view: NavigationView,
    pages: Vec<(Key, String)>,
    finder: Finder,
}

fn page(form: &Form) -> Option<&Page> {
    form.pages.iter().find(|page| page.key == form.page)
}

/// Reads something from the form that a window has now.
pub fn read<T>(surface: Surface, what: impl FnOnce(&Form) -> Option<T>) -> Option<T> {
    with(|state| {
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface)?;
        match &window.frame.content {
            Content::Form(form) => what(form),
            _ => None,
        }
    })
}

/// The button that a key stands for.
fn button(surface: Surface, role: ButtonRole) -> Option<Key> {
    read(surface, |form| {
        let mut buttons = form.buttons.iter();
        let button = buttons.find(|button| button.role == role && button.enabled)?;
        Some(button.key.clone())
    })
}

/// Lets a screen reader say something that has happened in the window. The
/// words come from the control with the keyboard, because the window itself
/// is nothing that a reader knows. A reader passes over an app that is not in
/// front, but reads the messages of the system.
pub fn say(surface: Surface, words: &str) -> Result<()> {
    if surface == Surface::Picker && picker::is_quiet() {
        tray::tell_reader(words);
        return Ok(());
    }
    let Some(root) = with(|state| {
        if surface == Surface::Picker {
            let panel = state.picker.as_ref()?;
            panel.frame.as_ref()?;
            return Some(panel.root().clone());
        }
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface)?;
        Some(window.root.clone())
    }) else {
        return Ok(());
    };
    let focus = FocusManager::GetFocusedElementWithRoot(&root.XamlRoot()?)?;
    let peer = FrameworkElementAutomationPeer::CreatePeerForElement(&focus.cast::<UIElement>()?)?;
    peer.RaiseNotificationEvent(
        AutomationNotificationKind::ActionCompleted,
        AutomationNotificationProcessing::All,
        &text(words),
        &text("said"),
    )
}

/// Takes a window out of the state. While it is out, its controls report
/// nothing, so the shell can change them.
fn take(surface: Surface) -> Option<Window> {
    with(|state| {
        let mut windows = state.windows.iter();
        let at = windows.position(|window| window.frame.surface == surface)?;
        Some(state.windows.swap_remove(at))
    })
}

pub fn show(frame: Frame) {
    let surface = frame.surface;
    let old = take(surface);
    // The same frame again asks for the window itself.
    let comes_forward = old
        .as_ref()
        .is_none_or(|old| old.frame.serial == frame.serial);
    let mut this = match old.map_or_else(|| Window::new(&frame), Ok) {
        Ok(this) => this,
        Err(error) => return report(Signal::Failed(ShellProblem::System(error.message()))),
    };
    let mut late = Late::new();
    failed(this.draw(frame, &mut late));
    let wanted = this.frame.dialog.as_ref();
    let opens = Front::change(&mut this.front, &this.stage, surface, wanted, &mut late);
    let (window, root, stage) = (this.window.clone(), this.root.clone(), this.stage.clone());
    with(|state| state.windows.push(this));
    if comes_forward {
        failed(bring(&window));
    }
    match opens {
        Ok(Some(opens)) => failed(begin(opens, surface, &window, &stage, &root)),
        Ok(None) => {}
        Err(error) => report(Signal::Failed(ShellProblem::System(error.message()))),
    }
    for (key, typed) in late {
        act(surface, Action::Used(key, Change::Typed(typed)));
    }
}

fn begin(
    opens: Opens,
    surface: Surface,
    window: &crate::native::winui::Window,
    stage: &Stage,
    root: &Grid,
) -> Result<()> {
    let owner = window.AppWindow()?.Id()?.Value;
    opens.begin(surface, stage, &root.cast()?, owner)
}

/// Shows the window in front of the others.
fn bring(window: &crate::native::winui::Window) -> Result<()> {
    let frame = window.AppWindow()?;
    let presenter: OverlappedPresenter = frame.Presenter()?.cast()?;
    if presenter.State()? == OverlappedPresenterState::Minimized {
        presenter.Restore()?;
    }
    window.Activate()?;
    win32::to_front(frame.Id()?.Value);
    Ok(())
}

pub fn hide(surface: Surface) {
    let Some(this) = take(surface) else {
        return;
    };
    failed(this.close());
}

/// Shows a row that the search has found.
pub fn go_to(surface: Surface, page: Key, row: Key) {
    let is_there = read(surface, |form| Some(form.page == page)) == Some(true);
    let Some(mut this) = take(surface) else {
        return;
    };
    if let Some(navigation) = &this.navigation {
        failed(navigation.close());
    }
    this.wanted = Some((page.clone(), row));
    if is_there {
        failed(this.reveal());
    }
    with(|state| state.windows.push(this));
    if !is_there {
        press(surface, &page);
    }
}

/// The size of a window that is neither minimized nor as large as the screen.
fn extent(frame: &AppWindow) -> Result<Option<Extent>> {
    let presenter: OverlappedPresenter = frame.Presenter()?.cast()?;
    if presenter.State()? != OverlappedPresenterState::Restored {
        return Ok(None);
    }
    let scale = win32::area_of(frame.Id()?.Value).scale;
    let size = frame.Size()?;
    let length = |pixels: i32| (f64::from(pixels) / scale).round() as u32;
    Ok(Some(Extent {
        width: length(size.Width),
        height: length(size.Height),
    }))
}

/// Reports the size of the window when it is another one than before.
fn tell_size(surface: Surface, window: &crate::native::winui::Window) -> Result<()> {
    let Some(extent) = extent(&window.AppWindow()?)? else {
        return Ok(());
    };
    let is_new = with(|state| {
        let is_new = !state.sizes.contains(&(surface, extent));
        state.sizes.retain(|(of, _)| *of != surface);
        state.sizes.push((surface, extent));
        is_new
    });
    if is_new {
        report(Signal::Sized(surface, extent));
    }
    Ok(())
}

/// The points of the screen for a length.
fn points(length: f64, scale: f64) -> i32 {
    (length * scale).round() as i32
}

/// Gives a window this size and the middle of its screen.
fn place(frame: &AppWindow, area: win32::Area, (width, height): (f64, f64)) -> Result<()> {
    let (across, down) = (area.right - area.left, area.bottom - area.top);
    let width = points(width, area.scale).min(across);
    let height = points(height, area.scale).min(down);
    frame.MoveAndResize(RectInt32 {
        X: area.left + (across - width) / 2,
        Y: area.top + (down - height) / 2,
        Width: width,
        Height: height,
    })
}

/// The bar of WinUI has a fixed height, which is too low for large text.
fn title_bar() -> Result<TitleBar> {
    let bar = TitleBar::new()?;
    let resources = bar.Resources()?;
    for (name, height) in [
        ("TitleBarCompactHeight", 32.0),
        ("TitleBarExpandedHeight", 48.0),
    ] {
        let height = PropertyValue::CreateDouble(height * text_scale())?;
        resources.Insert(&boxed(name)?, &height)?;
    }
    Ok(bar)
}

impl Window {
    fn new(frame: &Frame) -> Result<Window> {
        let surface = frame.surface;
        let has_pages = matches!(&frame.content, Content::Form(form) if form.pages.len() > 1);
        let window = crate::native::winui::Window::new()?;
        window.SetSystemBackdrop(&MicaBackdrop::new()?)?;
        window.SetExtendsContentIntoTitleBar(true)?;
        let root: Grid = xaml(
            "<Grid><Grid.RowDefinitions><RowDefinition Height='Auto'/><RowDefinition Height='*'/>\
             <RowDefinition Height='Auto'/></Grid.RowDefinitions></Grid>",
        )?;
        let bar = title_bar()?;
        root.Children()?.Append(&bar)?;
        let scroll: ScrollViewer = xaml(
            "<ScrollViewer HorizontalScrollMode='Disabled' \
             HorizontalScrollBarVisibility='Disabled'/>",
        )?;
        let navigation = match has_pages {
            true => Some(Navigation::new(surface, &bar, &scroll)?),
            false => None,
        };
        let view = match &frame.content {
            Content::Table(table) => Some(View::new(surface, table)?),
            _ => None,
        };
        let middle: FrameworkElement = match (&navigation, &view) {
            (_, Some(view)) => view.root.cast()?,
            (Some(navigation), _) => navigation.view.cast()?,
            _ => scroll.cast()?,
        };
        Grid::SetRow(&middle, 1)?;
        root.Children()?.Append(&middle)?;
        let end: Border = xaml(
            "<Border Background='{ThemeResource LayerFillColorDefaultBrush}' \
             BorderBrush='{ThemeResource CardStrokeColorDefaultBrush}' BorderThickness='0,1,0,0' \
             Padding='24,16'/>",
        )?;
        let mut buttons = Buttons::new(surface)?;
        buttons.room = IN_BAR;
        buttons
            .holder
            .SetHorizontalAlignment(HorizontalAlignment::Right)?;
        end.SetChild(&buttons.holder)?;
        Grid::SetRow(&end, 2)?;
        root.Children()?.Append(&end)?;
        window.SetContent(&root)?;
        window.SetTitleBar(&bar)?;
        let this = Window {
            frame: frame.clone(),
            window,
            root,
            bar,
            scroll,
            navigation,
            body: None,
            view,
            end,
            buttons,
            front: None,
            stage: Stage::default(),
            wanted: None,
            is_over: Rc::default(),
        };
        this.connect(surface)?;
        this.set_size(surface)?;
        Ok(this)
    }

    fn connect(&self, surface: Surface) -> Result<()> {
        let is_over = self.is_over.clone();
        keep(self.window.AppWindow()?.Closing(handler(
            move |_: &AppWindow, event: &AppWindowClosingEventArgs| {
                if !is_over.get() {
                    // The application closes the window, because something may
                    // still have to be asked.
                    event.SetCancel(true)?;
                    act(surface, Action::Dismissed);
                }
                Ok(())
            },
        )))?;
        // The settings can have changed while another app was in front.
        keep(self.window.Activated(handler(
            move |_: &IInspectable, event: &WindowActivatedEventArgs| {
                if event.WindowActivationState()? != WindowActivationState::Deactivated {
                    report(Signal::Opening(surface));
                    return Ok(());
                }
                let window = with(|state| {
                    let mut windows = state.windows.iter();
                    let window = windows.find(|window| window.frame.surface == surface)?;
                    Some(window.window.clone())
                });
                window.map_or(Ok(()), |window| tell_size(surface, &window))
            },
        )))?;
        let pane = self.navigation.as_ref().map(|part| part.view.clone());
        let search = match (&self.view, &self.navigation) {
            (Some(view), _) => view.search.clone(),
            (_, Some(navigation)) => Some(navigation.finder.field.clone()),
            _ => None,
        };
        if let Some(search) = search {
            // Control+F goes to the search from any place of the window.
            let find = KeyboardAccelerator::new()?;
            find.SetKey(VirtualKey::F)?;
            find.SetModifiers(VirtualKeyModifiers::Control)?;
            keep(find.Invoked(handler(
                move |_: &KeyboardAccelerator, event: &KeyboardAcceleratorInvokedEventArgs| {
                    if let Some(pane) = &pane {
                        pane.SetIsPaneOpen(true)?;
                    }
                    search.Focus(FocusState::Keyboard)?;
                    event.SetHandled(true)
                },
            )))?;
            self.root.KeyboardAccelerators()?.Append(&find)?;
            // Without a tip about the keys over every part of the window.
            self.root
                .SetKeyboardAcceleratorPlacementMode(KeyboardAcceleratorPlacementMode::Hidden)?;
        }
        // After the control with the keyboard had its turn.
        keep(self.root.KeyDown(handler(
            move |_: &IInspectable, event: &KeyRoutedEventArgs| {
                let is_line = || -> Result<bool> {
                    let field: TextBox = event.OriginalSource()?.cast()?;
                    Ok(!field.AcceptsReturn()?)
                };
                let key = match event.Key()? {
                    VirtualKey::Escape => button(surface, ButtonRole::Cancel),
                    VirtualKey::Enter if is_line().unwrap_or(false) => {
                        button(surface, ButtonRole::Default)
                    }
                    _ => None,
                };
                if let Some(key) = key {
                    event.SetHandled(true)?;
                    press(surface, &key);
                }
                Ok(())
            },
        )))
    }

    /// The size the window had before, or a fitting one.
    fn set_size(&self, surface: Surface) -> Result<()> {
        let frame = self.window.AppWindow()?;
        let area = win32::area_at(win32::pointer());
        let (least, width) = match self.navigation {
            Some(_) => SETTINGS,
            None => EDITOR,
        };
        let (width, height) = match self.view {
            Some(_) => table::SIZE,
            None => (width, HEIGHT),
        };
        // Large text needs a larger window, as far as the screen has room.
        let text_scale = text_scale();
        let least = points(least * text_scale, area.scale).min(area.right - area.left);
        let (width, height) = (width * text_scale, height * text_scale);
        let presenter: OverlappedPresenter = frame.Presenter()?.cast()?;
        presenter.SetPreferredMinimumWidth(Some(least))?;
        presenter.SetPreferredMinimumHeight(Some(points(LEAST_HEIGHT, area.scale)))?;
        let known = with(|state| state.sizes.iter().find(|(of, _)| *of == surface).copied());
        if let Some((_, extent)) = known {
            let size = (f64::from(extent.width), f64::from(extent.height));
            return place(&frame, area, size);
        }
        place(&frame, area, (width, height))?;
        if self.navigation.is_some() || self.view.is_some() {
            return Ok(());
        }
        // An editor is as high as its rows, up to what the screen has. They
        // have a height only once they are on it.
        let (scroll, bar, end) = (self.scroll.clone(), self.bar.clone(), self.end.clone());
        let is_done = Cell::new(false);
        keep(
            self.root
                .Loaded(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                    if is_done.replace(true) {
                        return Ok(());
                    }
                    let rows: UIElement = scroll.Content()?.cast()?;
                    let rows = f64::from(rows.DesiredSize()?.Height);
                    let height = rows + bar.ActualHeight()? + end.ActualHeight()? + 2.0;
                    place(&frame, area, (width, height.max(LEAST_HEIGHT)))
                })),
        )
    }

    /// The task bar has a window called "Settings" already, so the name of
    /// the program follows there.
    fn set_title(&self, title: &str) -> Result<()> {
        self.bar.SetTitle(&text(title))?;
        match title.contains(PROGRAM) {
            true => self.window.SetTitle(&text(title)),
            false => self.window.SetTitle(&text(&format!("{title} - {PROGRAM}"))),
        }
    }

    fn draw(&mut self, frame: Frame, late: &mut Late) -> Result<()> {
        self.root.SetFlowDirection(if frame.is_rtl {
            FlowDirection::RightToLeft
        } else {
            FlowDirection::LeftToRight
        })?;
        let surface = frame.surface;
        match &frame.content {
            Content::Form(form) => self.set_title(&form.title)?,
            Content::Table(table) => self.set_title(&table.title)?,
            // A surface has one kind of content.
            _ => return Ok(()),
        }
        let form = match (&frame.content, &mut self.view) {
            (Content::Form(form), _) => form,
            (Content::Table(table), Some(view)) => {
                view.set(table, late)?;
                self.buttons.set(&table.buttons)?;
                show_part(&self.end, !table.buttons.is_empty())?;
                self.frame = frame;
                return Ok(());
            }
            _ => return Ok(()),
        };
        if let Some(navigation) = &mut self.navigation {
            navigation.set(form)?;
        }
        let mut buttons: Vec<Button> = form.buttons.clone();
        // The main button is the first one in Windows, and the way out the
        // last.
        buttons.sort_by_key(|button| match button.role {
            ButtonRole::Default => 0,
            ButtonRole::Normal | ButtonRole::Destructive => 1,
            ButtonRole::Cancel => 2,
        });
        debug_assert!(buttons.iter().all(|button| button.look != ButtonLook::Icon));
        self.buttons.set(&buttons)?;
        show_part(&self.end, !buttons.is_empty())?;
        if let Some(page) = page(form) {
            let shown = match &self.frame.content {
                Content::Form(old) if self.body.is_some() => Some(&old.page),
                _ => None,
            };
            if shown == Some(&form.page)
                && let Some(body) = &mut self.body
            {
                body.set(&page.sections, late)?;
            } else {
                let title = self.navigation.is_some().then_some(page.label.as_str());
                let mut body = Body::new(surface, title)?;
                body.set(&page.sections, late)?;
                body.panel.SetMaxWidth(1000.0 * text_scale())?;
                body.panel.SetPadding(match self.navigation {
                    Some(_) => Thickness {
                        Left: 36.0,
                        Top: 24.0,
                        Right: 36.0,
                        Bottom: 36.0,
                    },
                    None => Thickness {
                        Left: 24.0,
                        Top: 8.0,
                        Right: 24.0,
                        Bottom: 24.0,
                    },
                })?;
                // Alone in the scrolling part it would be drawn too far to the
                // right as soon as there is more room than it takes.
                let whole = Grid::new()?;
                whole.Children()?.Append(&body.panel)?;
                self.scroll.SetContent(&whole)?;
                self.scroll
                    .ChangeViewWithOptionalAnimation(None, Some(0.0), None, true)?;
                self.body = Some(body);
            }
        }
        let old = std::mem::replace(&mut self.frame, frame);
        if let (Some(body), Content::Form(old), Content::Form(form)) =
            (&self.body, &old.content, &self.frame.content)
        {
            body.show(form.reveals(old), &self.scroll)?;
        }
        self.reveal()
    }

    /// Goes to the row that the user chose in the search, when its page is the
    /// one that is shown.
    fn reveal(&mut self) -> Result<()> {
        let (Some(body), Content::Form(form)) = (&self.body, &self.frame.content) else {
            return Ok(());
        };
        match self.wanted.take_if(|(page, _)| *page == form.page) {
            Some((_, row)) => body.go_to(&row),
            None => Ok(()),
        }
    }

    /// Closes the window and remembers its size.
    pub fn close(mut self) -> Result<()> {
        self.is_over.set(true);
        if let Some(front) = self.front.take() {
            failed(front.end(&self.stage));
        }
        if let Some(view) = &self.view {
            view.remember();
        }
        failed(tell_size(self.frame.surface, &self.window));
        self.window.Close()
    }
}

impl Navigation {
    fn new(surface: Surface, bar: &TitleBar, content: &ScrollViewer) -> Result<Navigation> {
        let view = NavigationView::new()?;
        view.SetIsSettingsVisible(false)?;
        view.SetIsBackButtonVisible(NavigationViewBackButtonVisible::Collapsed)?;
        view.SetIsPaneToggleButtonVisible(false)?;
        view.SetPaneDisplayMode(NavigationViewPaneDisplayMode::Auto)?;
        // Either the names are beside the page, or they open over it.
        let pane = (PANE.0 * text_scale()).min(PANE.1);
        let narrow = pane + PAGE * text_scale();
        view.SetCompactModeThresholdWidth(narrow)?;
        view.SetExpandedModeThresholdWidth(narrow)?;
        view.SetOpenPaneLength(pane)?;
        view.SetContent(content)?;
        let finder = Finder::new(surface)?;
        view.SetAutoSuggestBox(&finder.field)?;
        keep(view.SelectionChanged(handler(
            move |_: &NavigationView, event: &NavigationViewSelectionChangedEventArgs| {
                let item = event.SelectedItem();
                let chosen = item.ok().and_then(|item| key_of(&item));
                if let Some(chosen) = chosen
                    && read(surface, |form| Some(form.page != chosen)) == Some(true)
                {
                    press(surface, &chosen);
                }
                Ok(())
            },
        )))?;
        let button = bar.clone();
        keep(view.DisplayModeChanged(handler(
            move |_: &NavigationView, event: &NavigationViewDisplayModeChangedEventArgs| {
                let is_narrow = event.DisplayMode()? != NavigationViewDisplayMode::Expanded;
                button.SetIsPaneToggleButtonVisible(is_narrow)
            },
        )))?;
        let pane = view.clone();
        keep(
            bar.PaneToggleRequested(handler(move |_: &TitleBar, _: &IInspectable| {
                pane.SetIsPaneOpen(!pane.IsPaneOpen()?)
            })),
        )?;
        Ok(Navigation {
            view,
            pages: Vec::new(),
            finder,
        })
    }

    /// Closes the names of the pages where they are open over the page.
    fn close(&self) -> Result<()> {
        if self.view.DisplayMode()? != NavigationViewDisplayMode::Expanded {
            self.view.SetIsPaneOpen(false)?;
        }
        Ok(())
    }

    fn set(&mut self, form: &Form) -> Result<()> {
        self.finder.set(form)?;
        let items = self.view.MenuItems()?;
        let pages: Vec<(Key, String)> = form
            .pages
            .iter()
            .map(|page| (page.key.clone(), page.label.clone()))
            .collect();
        if self.pages != pages {
            items.Clear()?;
            for page in &form.pages {
                let item = NavigationViewItem::new()?;
                item.SetContent(&boxed(&page.label)?)?;
                if let Some(icon) = &page.icon {
                    item.SetIcon(&images::icon(icon, None, 16.0)?)?;
                }
                mark(&item, &page.key)?;
                name(&item, &page.label)?;
                items.Append(&item)?;
            }
            self.pages = pages;
        }
        let at = form.pages.iter().position(|page| page.key == form.page);
        let Some(at) = at.and_then(|at| u32::try_from(at).ok()) else {
            return Ok(());
        };
        let item = items.GetAt(at)?;
        if self.view.SelectedItem().ok().as_ref() != Some(&item) {
            self.view.SetSelectedItem(&item)?;
        }
        Ok(())
    }
}
