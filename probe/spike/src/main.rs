//! Trial: does WinUI 3 work through generated bindings, beside the program
//! and without an installed runtime?
#![allow(clippy::all)]
#[allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused, clippy::all)]
mod winui;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows_core::{HSTRING, InRef, Interface, Ref, Result, implement_decl};
use winui::*;

thread_local! {
    static VALUES: RefCell<HashMap<u64, Rc<dyn Any>>> = RefCell::default();
    static KEEP: RefCell<Vec<Box<dyn Any>>> = RefCell::default();
}

/// Lets a handler hold what only the UI thread may touch.
fn local<A, B>(f: impl Fn(&A, &B) + 'static) -> impl Fn(InRef<'_, A>, InRef<'_, B>) + Send + Sync
where
    A: windows_core::RuntimeType + 'static,
    B: windows_core::RuntimeType + 'static,
{
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let f: Rc<dyn Fn(&A, &B)> = Rc::new(f);
    VALUES.with_borrow_mut(|values| values.insert(id, Rc::new(f)));
    move |a, b| {
        let f = VALUES.with_borrow(|values| values.get(&id).cloned());
        if let (Some(f), Ok(a), Ok(b)) = (f, a.ok(), b.ok()) {
            f.downcast_ref::<Rc<dyn Fn(&A, &B)>>().unwrap()(a, b);
        }
    }
}

fn keep(value: impl Any) {
    KEEP.with_borrow_mut(|keep| keep.push(Box::new(value)));
}

implement_decl! {
    #[compose]
    impl Overrides as pub Overrides_Impl: [IApplicationOverrides, IXamlMetadataProvider]
}

pub struct Overrides {
    provider: OnceLock<XamlControlsXamlMetaDataProvider>,
}

impl Overrides {
    fn provider(&self) -> Result<XamlControlsXamlMetaDataProvider> {
        if let Some(provider) = self.provider.get() {
            return Ok(provider.clone());
        }
        let provider = XamlControlsXamlMetaDataProvider::new()?;
        Ok(self.provider.get_or_init(|| provider).clone())
    }
}

impl IApplicationOverrides_Impl for Overrides_Impl {
    fn OnLaunched(&self, _: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        let result = launched();
        if let Err(error) = &result {
            println!("launch failed: {error:?}");
        }
        result
    }
}

impl IXamlMetadataProvider_Impl for Overrides_Impl {
    fn GetXamlType(&self, name: &TypeName) -> Result<IXamlType> {
        self.provider()?.GetXamlType(name)
    }
    fn GetXamlTypeByFullName(&self, name: &HSTRING) -> Result<IXamlType> {
        self.provider()?.GetXamlTypeByFullName(name)
    }
    fn GetXmlnsDefinitions(&self) -> Result<windows_core::Array<XmlnsDefinition>> {
        self.provider()?.GetXmlnsDefinitions()
    }
}

const NS: &str = "xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'";

fn xaml<T: Interface>(text: &str) -> Result<T> {
    let end = text.find([' ', '>', '/']).unwrap();
    let text = format!("{} {NS}{}", &text[..end], &text[end..]);
    XamlReader::Load(&HSTRING::from(text))?.cast()
}

fn boxed(text: &str) -> Result<windows_core::IInspectable> {
    PropertyValue::CreateString(&HSTRING::from(text))
}

fn text(text: &str) -> Result<TextBlock> {
    let block = TextBlock::new()?;
    block.SetText(&HSTRING::from(text))?;
    Ok(block)
}

fn launched() -> Result<()> {
    let app = Application::Current()?;
    app.Resources()?.MergedDictionaries()?.Append(&XamlControlsResources::new()?)?;
    app.SetDispatcherShutdownMode(DispatcherShutdownMode::OnExplicitShutdown)?;
    println!("launched after {:?}", START.get().unwrap().elapsed());
    if std::env::args().any(|word| word == "time") { time() } else { show() }
}

static START: OnceLock<Instant> = OnceLock::new();

fn picker() -> Result<(Window, StackPanel)> {
    let window = Window::new()?;
    let app_window = window.AppWindow()?;
    let presenter: OverlappedPresenter = app_window.Presenter()?.cast()?;
    presenter.SetBorderAndTitleBar(true, false)?;
    presenter.SetIsResizable(false)?;
    presenter.SetIsAlwaysOnTop(true)?;
    app_window.SetIsShownInSwitchers(false)?;
    window.SetSystemBackdrop(&DesktopAcrylicBackdrop::new()?)?;
    let row = StackPanel::new()?;
    row.SetOrientation(Orientation::Horizontal)?;
    row.SetPadding(Thickness { Left: 12.0, Top: 12.0, Right: 12.0, Bottom: 12.0 })?;
    row.SetSpacing(4.0)?;
    window.SetContent(&row)?;
    Ok((window, row))
}

fn fill(row: &StackPanel) -> Result<()> {
    let children = row.Children()?;
    children.Clear()?;
    let mark: Border = xaml("<Border Background='#FF00FF' Width='12' Height='12' Margin='-10,-10,0,0' VerticalAlignment='Top'/>")?;
    children.Append(&mark)?;
    for (index, name) in ["Edge", "Firefox", "Chrome", "Work", "Vivaldi", "Reader"].iter().enumerate() {
        let button = Button::new()?;
        button.SetWidth(92.0)?;
        button.SetHeight(100.0)?;
        let column = StackPanel::new()?;
        column.SetSpacing(4.0)?;
        let icon = FontIcon::new()?;
        icon.SetGlyph(&HSTRING::from("\u{E774}"))?;
        icon.SetFontSize(40.0)?;
        column.Children()?.Append(&icon)?;
        column.Children()?.Append(&text(name)?)?;
        let digit = text(&(index + 1).to_string())?;
        digit.SetHorizontalAlignment(HorizontalAlignment::Center)?;
        column.Children()?.Append(&digit)?;
        button.SetContent(&column)?;
        children.Append(&button)?;
        if index == 0 {
            keep(button.Loaded(local({
                let button = button.clone();
                move |_: &windows_core::IInspectable, _: &RoutedEventArgs| { let _ = button.Focus(FocusState::Keyboard); }
            }))?);
        }
    }
    Ok(())
}

const X: i32 = 200;
const Y: i32 = 200;

/// The color on the screen, as the user sees it.
fn on_screen() -> u32 {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let color = GetPixel(screen, X + 14, Y + 6);
        ReleaseDC(std::ptr::null_mut(), screen);
        color
    }
}

fn time() -> Result<()> {
    let (window, row) = picker()?;
    let app_window = window.AppWindow()?;
    let count = Cell::new(0);
    let (asked, asks) = std::sync::mpsc::channel::<Option<Instant>>();
    std::thread::spawn(move || {
        let mut times = Vec::new();
        for start in asks {
            match start {
                Some(start) => {
                    while on_screen() != 0x00ff00ff {
                        if start.elapsed() > Duration::from_secs(5) { println!("never seen, color {:x}", on_screen()); std::process::exit(1); }
                    }
                    times.push(start.elapsed());
                }
                None => {
                    println!("the first link: {:?}", times[0]);
                    times.sort();
                    println!("median {:?}, slowest {:?} of {}", times[times.len() / 2], times[times.len() - 1], times.len());
                    std::process::exit(0);
                }
            }
        }
    });
    let tick = Rc::new(move || {
        let number = count.replace(count.get() + 1);
        if number % 2 == 1 {
            let _ = app_window.Hide();
            return;
        }
        if number == 60 { asked.send(None).unwrap(); return; }
        asked.send(Some(Instant::now())).unwrap();
        // Another place each time, so that an old picture does not count.
        let shown = fill(&row).and_then(|()| {
            app_window.MoveAndResize(RectInt32 { X, Y, Width: 620, Height: 150 })?;
            window.Activate()
        });
        if let Err(error) = shown { println!("failed: {error:?}"); std::process::exit(1); }
    });
    TICK.with_borrow_mut(|slot| *slot = Some(tick));
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetTimer(std::ptr::null_mut(), 0, 400, Some(tick_now)); }
    Ok(())
}

thread_local! { static TICK: RefCell<Option<Rc<dyn Fn()>>> = RefCell::default(); }

unsafe extern "system" fn tick_now(_: windows_sys::Win32::Foundation::HWND, _: u32, _: usize, _: u32) {
    let tick = TICK.with_borrow(Clone::clone);
    if let Some(tick) = tick { tick(); }
}

fn card(label: &str, help: &str, control: &UIElement) -> Result<Border> {
    let border: Border = xaml("<Border Background='{ThemeResource CardBackgroundFillColorDefaultBrush}' BorderBrush='{ThemeResource CardStrokeColorDefaultBrush}' BorderThickness='1' CornerRadius='4' Padding='16,12'/>")?;
    let grid: Grid = xaml("<Grid ColumnSpacing='16'><Grid.ColumnDefinitions><ColumnDefinition Width='*'/><ColumnDefinition Width='Auto'/></Grid.ColumnDefinitions></Grid>")?;
    let labels = StackPanel::new()?;
    labels.SetVerticalAlignment(VerticalAlignment::Center)?;
    labels.Children()?.Append(&text(label)?)?;
    let small: TextBlock = xaml("<TextBlock Style='{ThemeResource CaptionTextBlockStyle}' Foreground='{ThemeResource TextFillColorSecondaryBrush}' TextWrapping='Wrap'/>")?;
    small.SetText(&HSTRING::from(help))?;
    labels.Children()?.Append(&small)?;
    grid.Children()?.Append(&labels)?;
    Grid::SetColumn(&control.cast::<FrameworkElement>()?, 1)?;
    grid.Children()?.Append(control)?;
    border.SetChild(&grid)?;
    Ok(border)
}

fn show() -> Result<()> {
    let window = Window::new()?;
    window.SetTitle(&HSTRING::from("Viareto Settings"))?;
    window.SetSystemBackdrop(&MicaBackdrop::new()?)?;
    window.SetExtendsContentIntoTitleBar(true)?;
    let grid: Grid = xaml("<Grid><Grid.RowDefinitions><RowDefinition Height='Auto'/><RowDefinition Height='*'/></Grid.RowDefinitions></Grid>")?;
    let bar = TitleBar::new()?;
    bar.SetTitle(&HSTRING::from("Viareto Settings"))?;
    grid.Children()?.Append(&bar)?;
    window.SetTitleBar(&bar)?;
    let navigation = NavigationView::new()?;
    navigation.SetIsSettingsVisible(false)?;
    navigation.SetIsBackButtonVisible(NavigationViewBackButtonVisible::Collapsed)?;
    navigation.SetIsPaneToggleButtonVisible(false)?;
    navigation.SetPaneDisplayMode(NavigationViewPaneDisplayMode::Left)?;
    navigation.SetOpenPaneLength(220.0)?;
    for (name, glyph) in [("General", "\u{E713}"), ("Browsers", "\u{E774}"), ("Picker", "\u{E897}"), ("Links", "\u{E71B}"), ("Rules", "\u{E8FD}")] {
        let item = NavigationViewItem::new()?;
        item.SetContent(&boxed(name)?)?;
        let icon = FontIcon::new()?;
        icon.SetGlyph(&HSTRING::from(glyph))?;
        item.SetIcon(&icon)?;
        navigation.MenuItems()?.Append(&item)?;
        if name == "Browsers" { navigation.SetSelectedItem(&item)?; }
    }
    let scroll: ScrollViewer = xaml("<ScrollViewer><StackPanel Spacing='4' Padding='36,8,36,36' MaxWidth='1000'/></ScrollViewer>")?;
    let page: StackPanel = scroll.Content()?.cast()?;
    let title: TextBlock = xaml("<TextBlock Style='{ThemeResource TitleTextBlockStyle}' Margin='0,0,0,12'/>")?;
    title.SetText(&HSTRING::from("Browsers"))?;
    page.Children()?.Append(&title)?;

    let combo = ComboBox::new()?;
    combo.SetMinWidth(200.0)?;
    for name in ["Ask every time", "Microsoft Edge", "Firefox"] {
        let line = StackPanel::new()?;
        line.SetOrientation(Orientation::Horizontal)?;
        line.SetSpacing(8.0)?;
        let icon = FontIcon::new()?;
        icon.SetGlyph(&HSTRING::from("\u{E774}"))?;
        icon.SetFontSize(16.0)?;
        line.Children()?.Append(&icon)?;
        line.Children()?.Append(&text(name)?)?;
        let item = ComboBoxItem::new()?;
        item.SetContent(&line)?;
        combo.Items()?.Append(&item)?;
    }
    combo.SetSelectedIndex(1)?;
    page.Children()?.Append(&card("Primary browser", "Opens every link that no rule handles.", &combo.cast()?)?)?;
    let switch = ToggleSwitch::new()?;
    switch.SetIsOn(true)?;
    page.Children()?.Append(&card("Start at login", "The first link then opens without a delay.", &switch.cast()?)?)?;
    let code = TextBox::new()?;
    code.SetAcceptsReturn(true)?;
    code.SetFontFamily(&FontFamily::CreateInstanceWithName(&HSTRING::from("Cascadia Mono, Consolas"))?)?;
    code.SetIsSpellCheckEnabled(false)?;
    code.SetText(&HSTRING::from("$.url.hostname = \"example.com\";\r$.url.search = \"\";"))?;
    code.SetHeight(90.0)?;
    page.Children()?.Append(&code)?;

    let list = ListView::new()?;
    list.SetCanReorderItems(true)?;
    list.SetAllowDrop(true)?;
    for name in ["Work", "Rust documentation", "Banking"] {
        let item = ListViewItem::new()?;
        item.SetContent(&boxed(name)?)?;
        list.Items()?.Append(&item)?;
    }
    page.Children()?.Append(&list)?;

    let flyout = MenuFlyout::new()?;
    for (name, is_checked) in [("Ask Every Time", true), ("Microsoft Edge", false)] {
        let item = RadioMenuFlyoutItem::new()?;
        item.SetText(&HSTRING::from(name))?;
        let icon = FontIcon::new()?;
        icon.SetGlyph(&HSTRING::from("\u{E774}"))?;
        item.SetIcon(&icon)?;
        item.SetIsChecked(is_checked)?;
        flyout.Items()?.Append(&item)?;
    }
    flyout.Items()?.Append(&MenuFlyoutSeparator::new()?)?;
    let quit = MenuFlyoutItem::new()?;
    quit.SetText(&HSTRING::from("Quit Viareto"))?;
    keep(quit.Click(local(|_: &windows_core::IInspectable, _: &RoutedEventArgs| println!("quit")))?);
    flyout.Items()?.Append(&quit)?;
    combo.SetContextFlyout(&flyout)?;
    keep(combo.Loaded(local({
        let (combo, flyout) = (combo.clone(), flyout.clone());
        move |_: &windows_core::IInspectable, _: &RoutedEventArgs| { let _ = flyout.ShowAt(&combo); println!("shown after {:?}", START.get().unwrap().elapsed()); }
    }))?);

    navigation.SetContent(&scroll)?;
    Grid::SetRow(&navigation, 1)?;
    grid.Children()?.Append(&navigation)?;
    window.SetContent(&grid)?;
    window.AppWindow()?.MoveAndResize(RectInt32 { X: 40, Y: 20, Width: 900, Height: 680 })?;
    window.Activate()?;
    keep(window);
    Ok(())
}

fn main() {
    START.set(Instant::now()).unwrap();
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2);
    }
    let started = Application::Start(&ApplicationInitializationCallback::new(|_| {
        let app = Application::compose(Overrides { provider: OnceLock::new() })?;
        std::mem::forget(app);
        Ok(())
    }));
    println!("ended: {started:?}");
}
