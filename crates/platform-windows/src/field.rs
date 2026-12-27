//! A row of a form: its label, its control and what there is to say about it.
//!
//! WinUI reports a change of a control also when the shell made it, and
//! sometimes later. So each control has the value that both sides know, and
//! only another one is reported.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use viareto_ui_model::{
    Button as Description, ButtonLook, ButtonRole, Change, Choice, Control as Kinds, Key, Row,
    Shortcut, Size as Height, Surface, Symbol, TextField, TextKind, Time, Tone,
};
use windows_core::{IInspectable, Interface, Result};

use crate::native::winui::*;
use crate::shell::{change, press};
use crate::ui::{
    CODE_FONTS, Look, boxed, describe, handler, has_focus, keep, label, mark, name, resource,
    set_look, set_visible_text, show, text, text_scale, tooltip, xaml,
};
use crate::{images, keys, shortcuts};

/// Texts that the user has typed since the application described the window.
pub type Late = Vec<(Key, String)>;

/// The width of a field for one line.
pub const LINE: f64 = 260.0;
const CHOICE: f64 = 220.0;

/// What the space around the name of a button takes, in characters.
const PADDING: usize = 5;
/// The names that fit next to each other in a row, in characters. More
/// buttons are one below the other.
const IN_ROW: usize = 44;
/// The same for a bar as wide as the narrowest window.
pub const IN_BAR: usize = 54;

/// The buttons of a row or of a window, in their order.
pub struct Buttons {
    surface: Surface,
    pub holder: StackPanel,
    list: Vec<(Description, ButtonBase)>,
    /// How long the names together can be next to each other.
    pub room: usize,
}

impl Buttons {
    pub fn new(surface: Surface) -> Result<Buttons> {
        let holder = StackPanel::new()?;
        holder.SetOrientation(Orientation::Horizontal)?;
        holder.SetSpacing(8.0)?;
        Ok(Buttons {
            surface,
            holder,
            list: Vec::new(),
            room: IN_ROW,
        })
    }

    /// The controls, in their order.
    pub fn all(&self) -> impl Iterator<Item = &ButtonBase> {
        self.list.iter().map(|(_, button)| button)
    }

    pub fn set(&mut self, buttons: &[Description]) -> Result<()> {
        let looks = |button: &Description| (button.key.clone(), button.look, button.role);
        let is_same = self.list.len() == buttons.len()
            && self
                .list
                .iter()
                .zip(buttons)
                .all(|((old, _), new)| looks(old) == looks(new));
        if !is_same {
            let children = self.holder.Children()?;
            children.Clear()?;
            self.list.clear();
            for description in buttons {
                let button = button(self.surface, description)?;
                if description.look == ButtonLook::Button {
                    // Below each other they are equally wide.
                    button.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
                }
                children.Append(&button)?;
                self.list.push((description.clone(), button));
            }
        }
        for ((old, button), new) in self.list.iter_mut().zip(buttons) {
            if old != new {
                set_button(button, new)?;
                *old = new.clone();
            }
        }
        let length: usize = buttons
            .iter()
            .filter(|button| button.look != ButtonLook::Icon)
            .map(|button| button.label.chars().count() + PADDING)
            .sum();
        self.holder.SetOrientation(match length > self.room {
            true => Orientation::Vertical,
            false => Orientation::Horizontal,
        })?;
        show(&self.holder, !buttons.is_empty())
    }
}

/// A push button that reports its press.
pub fn button(surface: Surface, description: &Description) -> Result<ButtonBase> {
    let button: ButtonBase = match description.look {
        // The text of a link begins where the other texts do.
        ButtonLook::Link => xaml("<HyperlinkButton Padding='0,5,0,6'/>")?,
        _ => Button::new()?.cast()?,
    };
    mark(&button, &description.key)?;
    if description.look == ButtonLook::Icon {
        button.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
    } else if description.role == ButtonRole::Default && description.look == ButtonLook::Button {
        button.SetStyle(&resource::<Style>("AccentButtonStyle")?)?;
    }
    let key = description.key.clone();
    keep(
        button.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
            press(surface, &key);
            Ok(())
        })),
    )?;
    set_button(&button, description)?;
    Ok(button)
}

pub fn set_button(button: &ButtonBase, description: &Description) -> Result<()> {
    match (&description.icon, description.look) {
        (Some(icon), ButtonLook::Icon) => {
            button.SetContent(&images::picture(icon, None, 16.0)?)?;
            tooltip(button, &description.label)?;
        }
        (Some(icon), ButtonLook::Button) => {
            let both = line(8.0)?;
            both.Children()?
                .Append(&images::picture(icon, None, 16.0)?)?;
            both.Children()?
                .Append(&TextBlock::new().and_then(|block| {
                    block.SetText(&text(&description.label))?;
                    Ok(block)
                })?)?;
            button.SetContent(&both)?;
        }
        _ => button.SetContent(&boxed(&description.label)?)?,
    }
    name(button, &description.label)?;
    button.SetIsEnabled(description.enabled)
}

/// Things next to each other.
pub fn line(space: f64) -> Result<StackPanel> {
    let line = StackPanel::new()?;
    line.SetOrientation(Orientation::Horizontal)?;
    line.SetSpacing(space)?;
    Ok(line)
}

/// A control with one of several options.
pub struct Options {
    pub list: ComboBox,
    now: Vec<Choice>,
    /// The option of each line, and nothing for the title of a group.
    lines: Rc<RefCell<Vec<Option<Key>>>>,
    chosen: Rc<RefCell<Option<Key>>>,
}

impl Options {
    pub fn new(surface: Surface, key: &Key) -> Result<Options> {
        let list = ComboBox::new()?;
        mark(&list, key)?;
        let this = Options {
            list,
            now: Vec::new(),
            lines: Rc::default(),
            chosen: Rc::default(),
        };
        let (lines, chosen, key) = (this.lines.clone(), this.chosen.clone(), key.clone());
        keep(this.list.SelectionChanged(handler(
            move |list: &IInspectable, _: &SelectionChangedEventArgs| {
                let at = usize::try_from(list.cast::<ComboBox>()?.SelectedIndex()?).ok();
                let now = at.and_then(|at| lines.borrow().get(at).cloned().flatten());
                if let Some(now) = now
                    && chosen.replace(Some(now.clone())).as_ref() != Some(&now)
                {
                    change(surface, &key, Change::Chosen(now));
                }
                Ok(())
            },
        )))?;
        Ok(this)
    }

    fn draw(choice: &Choice) -> Result<ComboBoxItem> {
        let item = ComboBoxItem::new()?;
        let line = line(8.0)?;
        if let Some(icon) = &choice.icon {
            let picture = images::picture(icon, choice.badge.as_ref(), images::CHOICE)?;
            line.Children()?.Append(&picture)?;
        }
        let title = TextBlock::new()?;
        title.SetText(&text(&choice.label))?;
        title.SetVerticalAlignment(VerticalAlignment::Center)?;
        line.Children()?.Append(&title)?;
        item.SetContent(&line)?;
        item.SetIsEnabled(choice.enabled)?;
        name(&item, &choice.label)?;
        mark(&item, &choice.key)?;
        Ok(item)
    }

    pub fn set(&mut self, options: &[Choice], chosen: Option<&Key>) -> Result<()> {
        // Before the control says that it has changed.
        self.chosen.replace(chosen.cloned());
        if self.now != options {
            // The handler must not take the first line for a choice.
            self.lines.borrow_mut().clear();
            let items = self.list.Items()?;
            items.Clear()?;
            let mut lines = Vec::new();
            let mut group: Option<&String> = None;
            for option in options {
                if let Some(title) = &option.group
                    && group != Some(title)
                {
                    // A choice list has no titles. A line that cannot be
                    // chosen stands in for one.
                    let item = ComboBoxItem::new()?;
                    item.SetContent(&label(title, Look::Caption, Tone::Secondary)?)?;
                    item.SetIsEnabled(false)?;
                    name(&item, title)?;
                    items.Append(&item)?;
                    lines.push(None);
                }
                group = option.group.as_ref();
                items.Append(&Self::draw(option)?)?;
                lines.push(Some(option.key.clone()));
            }
            self.lines.replace(lines);
            self.now = options.to_vec();
        }
        let at = self.lines.borrow();
        let mut at = at.iter();
        let at = at.position(|line| line.is_some() && line.as_ref() == chosen);
        let at = at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1);
        if self.list.SelectedIndex()? != at {
            self.list.SetSelectedIndex(at)?;
        }
        Ok(())
    }
}

/// A switch, without the words "On" and "Off": the row says what it does.
pub struct Switch {
    pub switch: ToggleSwitch,
    is_on: Rc<Cell<bool>>,
}

impl Switch {
    pub fn new(surface: Surface, key: &Key) -> Result<Switch> {
        let switch: ToggleSwitch = xaml(
            // The control leaves room for the words, also when there are none.
            // In a contrast theme it has the color of a selected line when it
            // is on. The edge has the other color of that pair.
            "<ToggleSwitch OnContent='' OffContent='' MinWidth='0' Margin='0,0,-12,0'>\
             <ToggleSwitch.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries>\
             <ResourceDictionary x:Key='HighContrast'>\
             <SolidColorBrush x:Key='ToggleSwitchStrokeOn' \
             Color='{ThemeResource SystemColorHighlightTextColor}'/>\
             </ResourceDictionary></ResourceDictionary.ThemeDictionaries></ResourceDictionary>\
             </ToggleSwitch.Resources></ToggleSwitch>",
        )?;
        mark(&switch, key)?;
        let is_on: Rc<Cell<bool>> = Rc::default();
        let (known, key) = (is_on.clone(), key.clone());
        keep(switch.Toggled(handler(
            move |switch: &IInspectable, _: &RoutedEventArgs| {
                let now = switch.cast::<ToggleSwitch>()?.IsOn()?;
                if known.replace(now) != now {
                    change(surface, &key, Change::Switched(now));
                }
                Ok(())
            },
        )))?;
        Ok(Switch { switch, is_on })
    }

    pub fn set(&self, on: bool) -> Result<()> {
        self.is_on.set(on);
        if self.switch.IsOn()? != on {
            self.switch.SetIsOn(on)?;
        }
        Ok(())
    }
}

/// A time of day, with the hours the way the system writes them.
struct Clock {
    picker: TimePicker,
    now: Rc<Cell<Option<Time>>>,
}

impl Clock {
    /// WinUI counts in tenths of a microsecond.
    const MINUTE: i64 = 60 * 10_000_000;

    fn new(surface: Surface, key: &Key) -> Result<Clock> {
        let picker = TimePicker::new()?;
        mark(&picker, key)?;
        let now: Rc<Cell<Option<Time>>> = Rc::default();
        let (known, key) = (now.clone(), key.clone());
        keep(picker.TimeChanged(handler(
            move |_: &IInspectable, change_of: &TimePickerValueChangedEventArgs| {
                let minutes = change_of.NewTime()?.duration / Clock::MINUTE;
                let part = |part: i64| u8::try_from(part).ok();
                if let (Some(hour), Some(minute)) = (part(minutes / 60), part(minutes % 60)) {
                    let time = Time { hour, minute };
                    if known.replace(Some(time)) != Some(time) {
                        change(surface, &key, Change::Timed(time));
                    }
                }
                Ok(())
            },
        )))?;
        Ok(Clock { picker, now })
    }

    fn set(&self, time: Time) -> Result<()> {
        if self.now.replace(Some(time)) == Some(time) {
            return Ok(());
        }
        let minutes = i64::from(time.hour) * 60 + i64::from(time.minute);
        let mut span = self.picker.Time()?;
        span.duration = minutes * Clock::MINUTE;
        self.picker.SetTime(span)
    }
}

/// The texts of WinUI have a carriage return at the end of a line.
fn read(text: &windows_core::HSTRING) -> String {
    text.to_string_lossy()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// A field to type in.
pub struct Entry {
    pub field: TextBox,
    key: Key,
    known: Rc<RefCell<String>>,
}

impl Entry {
    pub fn new(surface: Surface, key: &Key, kind: TextKind) -> Result<Entry> {
        let field = TextBox::new()?;
        mark(&field, key)?;
        match kind {
            TextKind::Letter => {
                field.SetMaxLength(1)?;
                field.SetWidth(40.0 * text_scale())?;
                field.SetTextAlignment(TextAlignment::Center)?;
            }
            TextKind::Line | TextKind::Search => field.SetWidth(LINE * text_scale())?,
            TextKind::Lines(size) | TextKind::Code(size) => {
                field.SetAcceptsReturn(true)?;
                field.SetTextWrapping(TextWrapping::Wrap)?;
                let height = match size {
                    Height::Small => 72.0,
                    Height::Medium => 140.0,
                    Height::Large => 240.0,
                };
                field.SetHeight(height * text_scale())?;
            }
        }
        if matches!(kind, TextKind::Code(_)) {
            field.SetFontFamily(&FontFamily::CreateInstanceWithName(&text(CODE_FONTS))?)?;
            field.SetIsSpellCheckEnabled(false)?;
            field.SetIsTextPredictionEnabled(false)?;
            keep(field.PreviewKeyDown(handler(tab)))?;
        }
        let known: Rc<RefCell<String>> = Rc::default();
        let (there, own) = (known.clone(), key.clone());
        keep(field.TextChanged(handler(
            move |field: &IInspectable, _: &TextChangedEventArgs| {
                let now = read(&field.cast::<TextBox>()?.Text()?);
                if there.replace(now.clone()) != now {
                    change(surface, &own, Change::Typed(now));
                }
                Ok(())
            },
        )))?;
        Ok(Entry {
            field,
            key: key.clone(),
            known,
        })
    }

    pub fn set(&self, field: &TextField, late: &mut Late) -> Result<()> {
        self.field.SetPlaceholderText(&text(&field.example))?;
        let there = read(&self.field.Text()?);
        if there == field.text {
            self.known.replace(there);
        } else if has_focus(&self.field) {
            // The user types faster than the application answers.
            self.known.replace(there.clone());
            late.push((self.key.clone(), there));
        } else {
            self.known.replace(field.text.clone());
            self.field.SetText(&text(&field.text))?;
        }
        Ok(())
    }
}

/// In a field for code the Tab key types a tab, and Ctrl+Tab goes on to the
/// next control.
fn tab(field: &IInspectable, event: &KeyRoutedEventArgs) -> Result<()> {
    if event.Key()? != VirtualKey::Tab {
        return Ok(());
    }
    use viareto_ui_model::Modifier;
    let field: TextBox = field.cast()?;
    let held = keys::held();
    let has = |modifier| held.contains(&modifier);
    if has(Modifier::Control) {
        let next = match has(Modifier::Shift) {
            true => FocusNavigationDirection::Previous,
            false => FocusNavigationDirection::Next,
        };
        let options = FindNextElementOptions::new()?;
        options.SetSearchRoot(&field.XamlRoot()?.Content()?)?;
        FocusManager::TryMoveFocusWithOptions(next, &options)?;
        event.SetHandled(true)
    } else if held.is_empty() {
        field.SetSelectedText(&text("\t"))?;
        field.Select(field.SelectionStart()? + field.SelectionLength()?, 0)?;
        event.SetHandled(true)
    } else {
        Ok(())
    }
}

/// A field that takes the next combination of keys.
struct Recorder {
    holder: StackPanel,
    button: Button,
    clear: Button,
    now: Rc<RefCell<viareto_ui_model::Recorder>>,
    waits: Rc<Cell<bool>>,
}

impl Recorder {
    fn new(
        surface: Surface,
        key: &Key,
        description: &viareto_ui_model::Recorder,
    ) -> Result<Recorder> {
        let holder = line(4.0)?;
        let button = Button::new()?;
        button.SetMinWidth(160.0)?;
        mark(&button, key)?;
        let clear = Button::new()?;
        clear.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
        let cross = FontIcon::new()?;
        cross.SetGlyph(&text("\u{E711}"))?;
        cross.SetFontSize(12.0)?;
        clear.SetContent(&cross)?;
        clear.SetVerticalAlignment(VerticalAlignment::Stretch)?;
        mark(&clear, &key.part("clear"))?;
        holder.Children()?.Append(&clear)?;
        holder.Children()?.Append(&button)?;
        let this = Recorder {
            holder,
            button,
            clear,
            now: Rc::new(RefCell::new(description.clone())),
            waits: Rc::default(),
        };
        this.connect(surface, key)?;
        Ok(this)
    }

    fn connect(&self, surface: Surface, key: &Key) -> Result<()> {
        let own = key.clone();
        keep(
            self.clear
                .Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                    change(surface, &own, Change::Recorded(None));
                    Ok(())
                })),
        )?;
        let (now, waits) = (self.now.clone(), self.waits.clone());
        keep(self.button.Click(handler(
            move |button: &IInspectable, _: &RoutedEventArgs| {
                waits.set(true);
                // The keys have to reach this field, also those of Viareto.
                shortcuts::pause();
                write(&button.cast()?, &now.borrow(), true)
            },
        )))?;
        let (now, waits) = (self.now.clone(), self.waits.clone());
        keep(self.button.LostFocus(handler(
            move |button: &IInspectable, _: &RoutedEventArgs| match waits.replace(false) {
                true => {
                    shortcuts::resume();
                    write(&button.cast()?, &now.borrow(), false)
                }
                false => Ok(()),
            },
        )))?;
        // The keys count when they are released, because the keyboard repeats
        // keys that stay down.
        let pressed: Rc<RefCell<Option<Option<Shortcut>>>> = Rc::default();
        let (now, waits, taken) = (self.now.clone(), self.waits.clone(), pressed.clone());
        keep(self.button.PreviewKeyDown(handler(
            move |button: &IInspectable, event: &KeyRoutedEventArgs| {
                if !waits.get() {
                    return Ok(());
                }
                let held = keys::held();
                match event.Key()? {
                    VirtualKey::Escape if held.is_empty() => {
                        waits.set(false);
                        shortcuts::resume();
                        write(&button.cast()?, &now.borrow(), false)?;
                    }
                    VirtualKey::Back if held.is_empty() => {
                        taken.replace(Some(None));
                    }
                    _ => {
                        if let Some(name) = keys::name(event) {
                            taken.replace(Some(Some(Shortcut::new(&held, name))));
                        }
                    }
                }
                event.SetHandled(true)
            },
        )))?;
        let (now, waits, key) = (self.now.clone(), self.waits.clone(), key.clone());
        keep(self.button.PreviewKeyUp(handler(
            move |button: &IInspectable, event: &KeyRoutedEventArgs| {
                let Some(shortcut) = pressed.take() else {
                    // The key that pressed the button is still on its way up.
                    return Ok(());
                };
                waits.set(false);
                write(&button.cast()?, &now.borrow(), false)?;
                event.SetHandled(true)?;
                change(surface, &key, Change::Recorded(shortcut));
                shortcuts::resume();
                Ok(())
            },
        )))
    }

    fn set(&self, row: &Row, description: &viareto_ui_model::Recorder) -> Result<()> {
        self.now.replace(description.clone());
        write(&self.button, description, self.waits.get())?;
        show(&self.clear, description.shortcut.is_some())?;
        tooltip(&self.clear, &description.clear)?;
        name(
            &self.clear,
            &format!("{}: {}", description.clear, row.label),
        )?;
        name(
            &self.button,
            &format!("{}: {}", row.label, written(description)),
        )
    }
}

fn written(description: &viareto_ui_model::Recorder) -> String {
    match &description.shortcut {
        Some(shortcut) => keys::written(shortcut),
        None => description.empty.clone(),
    }
}

fn write(button: &Button, description: &viareto_ui_model::Recorder, waits: bool) -> Result<()> {
    let content = match waits {
        true => description.waiting.clone(),
        false => written(description),
    };
    button.SetContent(&boxed(&content)?)
}

/// What makes two rows the same control: when only the rest has changed, the
/// control stays and gets the new values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Switch,
    Choice,
    Text(TextKind),
    Time,
    Value,
    Buttons,
    Shortcut,
    Items,
    Note,
}

pub const fn kind(control: &Kinds) -> Kind {
    match control {
        Kinds::Switch(_) => Kind::Switch,
        Kinds::Choice { .. } => Kind::Choice,
        Kinds::Text(field) => Kind::Text(field.kind),
        Kinds::Time(_) => Kind::Time,
        Kinds::Value { .. } => Kind::Value,
        Kinds::Buttons(_) => Kind::Buttons,
        Kinds::Shortcut(_) => Kind::Shortcut,
        Kinds::Items(_) => Kind::Items,
        Kinds::Note { .. } => Kind::Note,
    }
}

/// A row as Windows 11 has it in its settings: a card with the label on the
/// left and the control on the right, or below when it needs the room.
pub struct Card {
    pub root: Border,
    title: TextBlock,
    foot: TextBlock,
    /// Before the words of a row that the organization manages.
    lock: FrameworkElement,
}

/// A note where nothing is wrong looks like the other rows and has only a
/// green sign. Several of them in green would hide the one with a problem.
const NOTE: &str = "<InfoBar IsOpen='True' IsClosable='False'>\
    <InfoBar.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries>\
    <ResourceDictionary x:Key='Light'>\
    <SolidColorBrush x:Key='InfoBarSuccessSeverityBackgroundBrush' \
    Color='{ThemeResource CardBackgroundFillColorDefault}'/></ResourceDictionary>\
    <ResourceDictionary x:Key='Default'>\
    <SolidColorBrush x:Key='InfoBarSuccessSeverityBackgroundBrush' \
    Color='{ThemeResource CardBackgroundFillColorDefault}'/></ResourceDictionary>\
    <ResourceDictionary x:Key='HighContrast'>\
    <SolidColorBrush x:Key='InfoBarSuccessSeverityBackgroundBrush' \
    Color='{ThemeResource SystemColorWindowColor}'/></ResourceDictionary>\
    </ResourceDictionary.ThemeDictionaries></ResourceDictionary></InfoBar.Resources></InfoBar>";

pub const CARD: &str = "<Border Background='{ThemeResource CardBackgroundFillColorDefaultBrush}' \
    BorderBrush='{ThemeResource CardStrokeColorDefaultBrush}' BorderThickness='1' \
    CornerRadius='{ThemeResource ControlCornerRadius}'/>";

impl Card {
    fn new(control: &FrameworkElement, is_tall: bool) -> Result<Card> {
        let root: Border = xaml(CARD)?;
        let grid: Grid = xaml(
            "<Grid ColumnSpacing='24' RowSpacing='8' Padding='16,12' MinHeight='66'>\
             <Grid.ColumnDefinitions><ColumnDefinition Width='*'/>\
             <ColumnDefinition Width='Auto'/></Grid.ColumnDefinitions>\
             <Grid.RowDefinitions><RowDefinition Height='*'/>\
             <RowDefinition Height='Auto'/></Grid.RowDefinitions></Grid>",
        )?;
        let texts = StackPanel::new()?;
        texts.SetVerticalAlignment(VerticalAlignment::Center)?;
        let title = label("", Look::Body, Tone::Plain)?;
        let foot = label("", Look::Caption, Tone::Secondary)?;
        let lock = images::symbol_icon(Symbol::Managed, 12.0)?;
        lock.SetVerticalAlignment(VerticalAlignment::Center)?;
        lock.SetMargin(Thickness {
            Right: 6.0,
            ..Thickness::default()
        })?;
        show(&lock, false)?;
        // Beside it the words still break into lines.
        let below: Grid = xaml(
            "<Grid><Grid.ColumnDefinitions><ColumnDefinition Width='Auto'/>\
             <ColumnDefinition Width='*'/></Grid.ColumnDefinitions></Grid>",
        )?;
        Grid::SetColumn(&foot, 1)?;
        below.Children()?.Append(&lock)?;
        below.Children()?.Append(&foot)?;
        texts.Children()?.Append(&title)?;
        texts.Children()?.Append(&below)?;
        grid.Children()?.Append(&texts)?;
        if is_tall {
            Grid::SetRow(control, 1)?;
            Grid::SetColumnSpan(control, 2)?;
            Grid::SetColumnSpan(&texts, 2)?;
        } else {
            Grid::SetColumn(control, 1)?;
            Grid::SetRowSpan(control, 2)?;
            Grid::SetRowSpan(&texts, 2)?;
            control.SetVerticalAlignment(VerticalAlignment::Center)?;
        }
        grid.Children()?.Append(control)?;
        root.SetChild(&grid)?;
        Ok(Card {
            root,
            title,
            foot,
            lock,
        })
    }

    fn set(&self, row: &Row) -> Result<()> {
        self.title.SetText(&text(&row.label))?;
        set_visible_text(&self.foot, foot(row))?;
        set_look(&self.foot, Look::Caption, foot_tone(row))?;
        show(&self.lock, row.is_managed)?;
        // The colors of a text have no state for this.
        self.title.SetOpacity(if row.enabled { 1.0 } else { 0.4 })
    }
}

/// The text below the label.
pub fn foot(row: &Row) -> Option<&str> {
    row.problem.as_deref().or(row.help.as_deref())
}

pub const fn foot_tone(row: &Row) -> Tone {
    match row.problem {
        Some(_) => Tone::Error,
        None => Tone::Secondary,
    }
}

/// The control of a row.
enum Input {
    Switch(Card, Switch),
    Choice(Card, Options),
    Entry(Card, Entry),
    Time(Card, Clock),
    Value(Card, TextBlock),
    Buttons(Card, Buttons),
    Shortcut(Card, Recorder),
    Note(InfoBar, Buttons),
}

pub struct Field {
    input: Input,
}

impl Field {
    /// The row without its values. A list is not a row, see `list.rs`.
    pub fn new(surface: Surface, row: &Row) -> Result<Option<Field>> {
        let key = &row.key;
        let input = match &row.control {
            Kinds::Switch(_) => {
                let switch = Switch::new(surface, key)?;
                Input::Switch(Card::new(&switch.switch.cast()?, false)?, switch)
            }
            Kinds::Choice { .. } => {
                let options = Options::new(surface, key)?;
                options.list.SetMinWidth(CHOICE)?;
                options.list.SetMaxWidth(CHOICE * 1.5 * text_scale())?;
                Input::Choice(Card::new(&options.list.cast()?, false)?, options)
            }
            Kinds::Text(field) => {
                let entry = Entry::new(surface, key, field.kind)?;
                let is_tall = matches!(field.kind, TextKind::Lines(_) | TextKind::Code(_));
                Input::Entry(Card::new(&entry.field.cast()?, is_tall)?, entry)
            }
            Kinds::Time(_) => {
                let clock = Clock::new(surface, key)?;
                Input::Time(Card::new(&clock.picker.cast()?, false)?, clock)
            }
            Kinds::Value { .. } => {
                let value = label("", Look::Body, Tone::Plain)?;
                value.SetIsTextSelectionEnabled(true)?;
                mark(&value, key)?;
                Input::Value(Card::new(&value.cast()?, true)?, value)
            }
            Kinds::Buttons(_) => {
                let buttons = Buttons::new(surface)?;
                Input::Buttons(Card::new(&buttons.holder.cast()?, false)?, buttons)
            }
            Kinds::Shortcut(description) => {
                let recorder = Recorder::new(surface, key, description)?;
                Input::Shortcut(Card::new(&recorder.holder.cast()?, false)?, recorder)
            }
            Kinds::Note { .. } => {
                let bar: InfoBar = xaml(NOTE)?;
                mark(&bar, key)?;
                let buttons = Buttons::new(surface)?;
                buttons.holder.SetMargin(Thickness {
                    Left: 0.0,
                    Top: 0.0,
                    Right: 0.0,
                    Bottom: 16.0,
                })?;
                bar.SetContent(&buttons.holder)?;
                Input::Note(bar, buttons)
            }
            Kinds::Items(_) => return Ok(None),
        };
        Ok(Some(Field { input }))
    }

    pub fn element(&self) -> Result<UIElement> {
        match &self.input {
            Input::Switch(card, _)
            | Input::Choice(card, _)
            | Input::Entry(card, _)
            | Input::Time(card, _)
            | Input::Value(card, _)
            | Input::Buttons(card, _)
            | Input::Shortcut(card, _) => card.root.cast(),
            Input::Note(bar, _) => bar.cast(),
        }
    }

    /// Brings the row to the state of the description.
    pub fn set(&mut self, row: &Row, late: &mut Late) -> Result<()> {
        match (&mut self.input, &row.control) {
            (Input::Switch(card, switch), Kinds::Switch(on)) => {
                card.set(row)?;
                switch.set(*on)?;
                name(&switch.switch, &row.label)?;
                describe(&switch.switch, foot(row).unwrap_or_default())?;
                switch.switch.SetIsEnabled(row.enabled)
            }
            (Input::Choice(card, now), Kinds::Choice { options, chosen }) => {
                card.set(row)?;
                now.set(options, chosen.as_ref())?;
                name(&now.list, &row.label)?;
                describe(&now.list, foot(row).unwrap_or_default())?;
                now.list.SetIsEnabled(row.enabled)
            }
            (Input::Entry(card, entry), Kinds::Text(field)) => {
                card.set(row)?;
                entry.set(field, late)?;
                name(&entry.field, &row.label)?;
                describe(&entry.field, foot(row).unwrap_or_default())?;
                entry.field.SetIsEnabled(row.enabled)
            }
            (Input::Time(card, clock), Kinds::Time(time)) => {
                card.set(row)?;
                clock.set(*time)?;
                name(&clock.picker, &row.label)?;
                describe(&clock.picker, foot(row).unwrap_or_default())?;
                clock.picker.SetIsEnabled(row.enabled)
            }
            (
                Input::Value(card, value),
                Kinds::Value {
                    text: is,
                    tone,
                    code,
                },
            ) => {
                card.set(row)?;
                let look = if *code { Look::Code } else { Look::Body };
                set_look(value, look, *tone)?;
                value.SetText(&text(is))
            }
            (Input::Buttons(card, now), Kinds::Buttons(buttons)) => {
                card.set(row)?;
                now.set(&with_state(buttons, row.enabled))?;
                // Once for the row.
                match now.list.first() {
                    Some((_, first)) => describe(first, foot(row).unwrap_or_default()),
                    None => Ok(()),
                }
            }
            (Input::Shortcut(card, recorder), Kinds::Shortcut(description)) => {
                card.set(row)?;
                recorder.set(row, description)?;
                describe(&recorder.button, foot(row).unwrap_or_default())?;
                recorder.clear.SetIsEnabled(row.enabled)?;
                recorder.button.SetIsEnabled(row.enabled)
            }
            (Input::Note(bar, now), Kinds::Note { tone, buttons, .. }) => {
                let words = row.note().unwrap_or_default();
                bar.SetTitle(&text(&row.label))?;
                bar.SetMessage(&text(&words))?;
                bar.SetSeverity(match tone {
                    Tone::Success => InfoBarSeverity::Success,
                    Tone::Warning => InfoBarSeverity::Warning,
                    Tone::Error => InfoBarSeverity::Error,
                    Tone::Plain | Tone::Secondary | Tone::Info => InfoBarSeverity::Informational,
                })?;
                // Without the sign, a text of one line has no height of its own
                // in the bar, and the buttons cover it.
                bar.SetIsIconVisible(*tone != Tone::Plain || !buttons.is_empty())?;
                now.set(&with_state(buttons, row.enabled))?;
                // The bar cannot have the keyboard, so its button says why it
                // is there.
                match now.list.first() {
                    Some((_, first)) => describe(first, &format!("{}: {words}", row.label)),
                    None => Ok(()),
                }
            }
            // The key and the kind of the row were compared before.
            _ => Ok(()),
        }
    }
}

/// The buttons of a row that is off are off.
pub fn with_state(buttons: &[Description], is_enabled: bool) -> Vec<Description> {
    let with = |button: &Description| Description {
        enabled: button.enabled && is_enabled,
        ..button.clone()
    };
    buttons.iter().map(with).collect()
}
