//! The small parts that every surface uses.

use std::fmt;
use std::path::PathBuf;

/// The name of a control, unique within one description. The application
/// chooses it, a shell only gives it back.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Key(String);

impl Key {
    pub fn new(key: impl Into<String>) -> Key {
        Key(key.into())
    }

    /// The key of a control that belongs to this one, such as the switch of
    /// an entry in a list.
    pub fn part(&self, name: &str) -> Key {
        Key(format!("{}/{name}", self.0))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Key {
    fn from(key: &str) -> Key {
        Key::new(key)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A picture, by what it stands for. The shell finds it, in the size and the
/// colors that the place needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Icon {
    /// The icon of an installed app. `path` is its bundle, program or desktop
    /// entry.
    App { id: String, path: PathBuf },
    /// A picture file, such as the one of a browser profile.
    File(PathBuf),
    /// One of the platform's own symbols.
    Symbol(Symbol),
    /// A drawing of Viareto, by its name. Each shell brings the drawings in
    /// the format of its platform.
    Viareto(String),
}

/// A symbol by its meaning. A shell maps it to the platform's symbol set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Symbol {
    Add,
    Remove,
    Edit,
    Duplicate,
    Copy,
    Share,
    Open,
    Ask,
    PrivateWindow,
    NewWindow,
    Browser,
    App,
    Rule,
    /// A mode such as Work or Personal.
    Mode,
    Script,
    Link,
    /// A code of squares for a camera.
    QrCode,
    Keyboard,
    History,
    Log,
    Settings,
    Diagnostics,
    Advanced,
    Info,
    Success,
    Warning,
    Error,
    /// Nothing happens here.
    Nothing,
    /// The user cannot change it, because somebody else manages it.
    Managed,
}

/// What is shown on an icon to tell two profiles of a browser apart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Badge {
    Picture(Icon),
    Initials(String),
    /// Letters on a color that has a meaning of its own, such as the one of a
    /// container in Firefox: red, green and blue.
    Colored(String, [u8; 3]),
}

/// Whether letters on this color have to be black to be read.
pub fn is_light([red, green, blue]: [u8; 3]) -> bool {
    299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue) > 150_000
}

/// A size by name. The shell knows what it means on its platform.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

/// What a text or a sign means to the reader.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tone {
    #[default]
    Plain,
    /// Less important than the text around it.
    Secondary,
    Info,
    Success,
    Warning,
    Error,
}

impl Tone {
    /// What a screen reader says for a sign in this tone. `None` when the text
    /// beside it says everything.
    pub const fn spoken(self) -> Option<&'static str> {
        match self {
            Tone::Plain | Tone::Secondary | Tone::Info => None,
            Tone::Success => Some("OK"),
            Tone::Warning => Some("Warning"),
            Tone::Error => Some("Problem"),
        }
    }
}

/// A key that is held together with another one or with a click.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Modifier {
    Control,
    /// Option on a Mac.
    Alt,
    Shift,
    /// Command on a Mac, the Windows key or Super elsewhere.
    Command,
    /// Only a Mac reports it.
    Fn,
}

/// A key of the keyboard, by what it types or does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyName {
    /// In lower case. A shell writes it the way its platform does.
    Character(char),
    /// The key at a place of the keyboard, whatever it types. The names are
    /// those of the W3C, such as `KeyQ` for the key right of Tab. A shell
    /// writes what the key types in the user's layout.
    Place(&'static str),
    Function(u8),
    Return,
    Space,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

/// A combination of keys. The shell writes it the platform's way.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shortcut {
    pub modifiers: Vec<Modifier>,
    pub key: KeyName,
}

impl Shortcut {
    pub fn new(modifiers: &[Modifier], key: KeyName) -> Shortcut {
        let mut modifiers = modifiers.to_vec();
        modifiers.sort_unstable();
        modifiers.dedup();
        Shortcut { modifiers, key }
    }
}

/// What a button means, which decides its place and its key.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonRole {
    #[default]
    Normal,
    /// Return presses it.
    Default,
    /// Escape presses it.
    Cancel,
    /// It deletes something.
    Destructive,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonLook {
    #[default]
    Button,
    /// Text that opens a page.
    Link,
    /// Only the icon. The label is the tooltip.
    Icon,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Button {
    pub key: Key,
    pub label: String,
    pub icon: Option<Icon>,
    pub shortcut: Option<Shortcut>,
    pub role: ButtonRole,
    pub look: ButtonLook,
    pub enabled: bool,
}

impl Button {
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Button {
        Button {
            key: key.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            role: ButtonRole::Normal,
            look: ButtonLook::Button,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Button {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: Shortcut) -> Button {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn role(mut self, role: ButtonRole) -> Button {
        self.role = role;
        self
    }

    pub fn look(mut self, look: ButtonLook) -> Button {
        self.look = look;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Button {
        self.enabled = enabled;
        self
    }
}
