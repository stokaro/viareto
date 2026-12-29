//! Reads the windows as a screen reader does, and uses them with the keyboard
//! and the pointer of the system. Only for the tests.

mod paint;

use std::path::Path;

use windows::Win32::Foundation::{GENERIC_WRITE, HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    HPALETTE, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICBitmapSource, IWICImagingFactory, WICBitmapEncoderNoCache, WICBitmapIgnoreAlpha,
    WICConvertBitmapSource, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetSystemMetrics, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
};
use windows_core::{BSTR, HSTRING, Interface, Result};

/// The tree that the system gives to a screen reader. It must not be used on
/// the thread of the windows, which has to answer meanwhile.
pub struct Reader {
    system: IUIAutomation,
}

/// An element with what a screen reader says about it.
#[derive(Clone)]
pub struct Seen {
    element: IUIAutomationElement,
    pub kind: UIA_CONTROLTYPE_ID,
    pub name: String,
    pub key: String,
    pub is_enabled: bool,
}

/// How a control is used without a pointer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    Press,
    Toggle,
    Select,
    Open,
}

impl Reader {
    pub fn new() -> Result<Reader> {
        // SAFETY: the thread of the tests is new, and keeps COM until the
        // program ends.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let system = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            Ok(Reader { system })
        }
    }

    fn look(element: IUIAutomationElement) -> Result<Seen> {
        // SAFETY: the element counts its references, as in every call here.
        unsafe {
            Ok(Seen {
                kind: element.CurrentControlType()?,
                name: element.CurrentName()?.display().to_string(),
                key: element.CurrentAutomationId()?.display().to_string(),
                is_enabled: element.CurrentIsEnabled()?.as_bool(),
                element,
            })
        }
    }

    /// The windows of this program: also a menu has one.
    pub fn windows(&self) -> Result<Vec<Seen>> {
        let own = i32::try_from(std::process::id()).unwrap_or_default();
        // SAFETY: as above, and the condition lives until the call returns.
        unsafe {
            let is_own = self
                .system
                .CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(own))?;
            let found = self
                .system
                .GetRootElement()?
                .FindAll(TreeScope_Children, &is_own)?;
            let count = found.Length()?;
            (0..count)
                .map(|at| Self::look(found.GetElement(at)?))
                .collect()
        }
    }

    pub fn window(&self, window: u64) -> Result<Seen> {
        // SAFETY: the system says so when the handle is not a window.
        Self::look(unsafe {
            self.system
                .ElementFromHandle(HWND(window as usize as *mut _))
        }?)
    }

    pub fn find(&self, below: &Seen, key: &str) -> Option<Seen> {
        // SAFETY: as above.
        let found = unsafe {
            let is_it = self
                .system
                .CreatePropertyCondition(
                    UIA_AutomationIdPropertyId,
                    &VARIANT::from(BSTR::from(key)),
                )
                .ok()?;
            below.element.FindFirst(TreeScope_Subtree, &is_it).ok()?
        };
        Self::look(found).ok()
    }

    /// What a screen reader says after the name and the state.
    pub fn description(&self, of: &Seen) -> Option<String> {
        let element: IUIAutomationElement6 = of.element.cast().ok()?;
        // SAFETY: as above.
        let words = unsafe { element.CurrentFullDescription() }.ok()?;
        Some(words.display().to_string())
    }

    pub fn children(&self, of: &Seen) -> Vec<Seen> {
        let mut children = Vec::new();
        // SAFETY: as above.
        unsafe {
            let Ok(walker) = self.system.ControlViewWalker() else {
                return children;
            };
            let mut next = walker.GetFirstChildElement(&of.element).ok();
            while let Some(element) = next {
                next = walker.GetNextSiblingElement(&element).ok();
                children.extend(Self::look(element));
            }
        }
        children
    }

    pub fn focused(&self) -> Option<Seen> {
        // SAFETY: as above.
        Self::look(unsafe { self.system.GetFocusedElement() }.ok()?).ok()
    }
}

impl Seen {
    /// The text in a field, or the chosen line of a choice.
    pub fn value(&self) -> Option<String> {
        // SAFETY: as in `Reader`.
        unsafe {
            let pattern = self
                .element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
            if let Ok(pattern) = pattern {
                return Some(pattern.CurrentValue().ok()?.display().to_string());
            }
            let pattern = self
                .element
                .GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId)
                .ok()?;
            let chosen = pattern.GetCurrentSelection().ok()?;
            Some(
                chosen
                    .GetElement(0)
                    .ok()?
                    .CurrentName()
                    .ok()?
                    .display()
                    .to_string(),
            )
        }
    }

    pub fn is_on(&self) -> Option<bool> {
        // SAFETY: as in `Reader`.
        unsafe {
            let pattern = self
                .element
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .ok()?;
            Some(pattern.CurrentToggleState().ok()? == ToggleState_On)
        }
    }

    pub fn is_selected(&self) -> bool {
        // SAFETY: as in `Reader`.
        unsafe {
            self.element
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                )
                .and_then(|pattern| pattern.CurrentIsSelected())
                .is_ok_and(|is_selected| is_selected.as_bool())
        }
    }

    pub fn act(&self, way: Way) -> Result<()> {
        // SAFETY: as in `Reader`.
        unsafe {
            match way {
                Way::Press => self
                    .element
                    .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
                    .Invoke(),
                Way::Toggle => self
                    .element
                    .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?
                    .Toggle(),
                Way::Select => self
                    .element
                    .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )?
                    .Select(),
                Way::Open => self
                    .element
                    .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                        UIA_ExpandCollapsePatternId,
                    )?
                    .Expand(),
            }
        }
    }

    pub fn focus(&self) -> Result<()> {
        // SAFETY: as in `Reader`.
        unsafe { self.element.SetFocus() }
    }

    /// Left, top, right and bottom on the screen.
    pub fn bounds(&self) -> [i32; 4] {
        // SAFETY: as in `Reader`.
        let bounds = unsafe { self.element.CurrentBoundingRectangle() }.unwrap_or_default();
        [bounds.left, bounds.top, bounds.right, bounds.bottom]
    }
}

fn send(inputs: &[INPUT]) {
    // SAFETY: the binding passes the number of the structures, and their size
    // is right.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, inputs.len(), "the system takes the input");
}

fn key(code: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn stroke(code: u16, up: bool) -> INPUT {
    // SAFETY: the function takes any number.
    let scan = unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_VSC) };
    // The arrows and the keys around them, the Windows keys, Control and Alt on
    // the right.
    let is_extended = matches!(code, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0xA3 | 0xA5);
    let mut flags = KEYBD_EVENT_FLAGS::default();
    if is_extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    key(VIRTUAL_KEY(code), scan as u16, flags)
}

/// Presses keys by their virtual codes, one while the ones before it are
/// down.
pub fn keys(codes: &[u16]) {
    let mut inputs: Vec<INPUT> = codes.iter().map(|code| stroke(*code, false)).collect();
    inputs.extend(codes.iter().rev().map(|code| stroke(*code, true)));
    send(&inputs);
}

/// Presses a key that stays down. Another call is what the keyboard sends
/// while the user holds it.
pub fn hold(code: u16) {
    send(&[stroke(code, false)]);
}

pub fn let_go(code: u16) {
    send(&[stroke(code, true)]);
}

/// The keys and the buttons of the mouse that are down.
pub fn held() -> Vec<u16> {
    // SAFETY: the function takes any number.
    let is_down = |code: &u16| unsafe { GetAsyncKeyState(i32::from(*code)) } < 0;
    (1..=0xFE).filter(is_down).collect()
}

/// Lets go of everything that is down. A test that ends in the middle leaves
/// its keys that way.
pub fn let_go_of_all() {
    for code in held() {
        match code {
            1 => mouse(MOUSEEVENTF_LEFTUP, (0, 0)),
            2 => mouse(MOUSEEVENTF_RIGHTUP, (0, 0)),
            // The other buttons, which no test presses.
            3..=6 => {}
            code => let_go(code),
        }
    }
}

/// Types a text, whatever the keyboard has.
pub fn write(text: &str) {
    for unit in text.encode_utf16() {
        send(&[
            key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
            key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
        ]);
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, (across, down): (i32, i32)) {
    send(&[INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: across,
                dy: down,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }]);
}

/// Moves the pointer to a place on the first screen.
pub fn point((x, y): (i32, i32)) {
    // SAFETY: the function takes any number.
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    // The screen has this many steps in both directions. The middle of a
    // pixel is what the user points at.
    let steps = |at: i32, size: i32| ((2 * at + 1) * 32768) / size;
    let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;
    mouse(flags, (steps(x, width), steps(y, height)));
}

pub fn press() {
    mouse(MOUSEEVENTF_LEFTDOWN, (0, 0));
}

pub fn release() {
    mouse(MOUSEEVENTF_LEFTUP, (0, 0));
}

/// Presses the other button of the mouse and lets it go.
pub fn click_right() {
    mouse(MOUSEEVENTF_RIGHTDOWN, (0, 0));
    mouse(MOUSEEVENTF_RIGHTUP, (0, 0));
}

/// The window of another program that has the keyboard: its number and title.
pub fn stranger() -> Option<(u64, String)> {
    let mut owner = 0;
    let mut title = [0; 200];
    // SAFETY: the system takes any handle, and the number and the text are ours
    // and live until the calls return.
    let (window, length) = unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, Some(&raw mut owner));
        (window, GetWindowTextW(window, &mut title))
    };
    let title = &title[..usize::try_from(length).unwrap_or_default()];
    let number = window.0 as usize as u64;
    (owner != std::process::id()).then(|| (number, String::from_utf16_lossy(title)))
}

/// Whether a window with this title is on the screen, also one of the system.
pub fn is_shown(title: &str) -> bool {
    let title = HSTRING::from(title);
    // SAFETY: the text lives until the call returns, and the system takes a
    // handle of a window that has gone.
    unsafe { FindWindowW(None, &title).is_ok_and(|window| IsWindowVisible(window).as_bool()) }
}

/// The part of the screen that a window takes, without its shadow.
pub fn frame(window: u64) -> Result<[i32; 4]> {
    let mut frame = RECT::default();
    // SAFETY: the rectangle is ours, and its size is right.
    unsafe {
        DwmGetWindowAttribute(
            HWND(window as usize as *mut _),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            size_of::<RECT>() as u32,
        )
    }?;
    Ok([frame.left, frame.top, frame.right, frame.bottom])
}

/// A detail of the application that has to be visible before a capture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Detail {
    Title,
    Switch,
}

/// Only a written frame becomes a file. A successful screen copy can still
/// show an empty window or the page behind a popup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capture {
    Blank,
    Missing(Detail),
    Written,
}

/// Check the very bitmap that the encoder will use. Control bounds come from
/// UI Automation in screen coordinates. Exclude extra space for popovers.
pub fn picture(
    [left, top, right, bottom]: [i32; 4],
    file: &Path,
    extra: Option<[i32; 2]>,
    details: &[(Detail, [i32; 4])],
) -> Result<Capture> {
    let (width, height) = (right - left, bottom - top);
    // SAFETY: every handle is given back once, after its last use, and the
    // name of the file lives until the end.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(copy, bitmap.into());
        let how = SRCCOPY | CAPTUREBLT;
        let copied = BitBlt(copy, 0, 0, width, height, Some(screen), left, top, how);
        SelectObject(copy, before);
        let picture =
            wic.CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), WICBitmapIgnoreAlpha);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        copied?;
        let picture = picture?.cast::<IWICBitmapSource>()?;
        if let Some([beside, below]) = extra {
            let window = WICRect {
                X: beside,
                Y: 0,
                Width: width - beside,
                Height: height - below,
            };
            let size = |n| u32::try_from(n).ok().filter(|n| *n > 0);
            let stride = size(window.Width)
                .and_then(|w| w.checked_mul(4))
                .ok_or_else(windows_core::Error::empty)?;
            let len = size(window.Height)
                .and_then(|h| h.checked_mul(stride))
                .ok_or_else(windows_core::Error::empty)?;
            let mut pixels = vec![0; len as usize];
            let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &picture)?;
            source.CopyPixels(&raw const window, stride, &mut pixels)?;
            let stride = stride as usize;
            if !paint::painted(&pixels, stride) {
                return Ok(Capture::Blank);
            }
            for &(kind, [x, y, end, lower]) in details {
                let origin = left + beside;
                let bounds = [
                    x.saturating_sub(origin),
                    y.saturating_sub(top),
                    end.saturating_sub(origin),
                    lower.saturating_sub(top),
                ];
                let visible = match kind {
                    Detail::Title => paint::long_label(&pixels, stride, bounds),
                    Detail::Switch => paint::filled(&pixels, stride, bounds),
                };
                if !visible {
                    return Ok(Capture::Missing(kind));
                }
            }
        }
        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(file), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut page = None;
        encoder.CreateNewFrame(&raw mut page, std::ptr::null_mut())?;
        let page = page.ok_or_else(windows_core::Error::empty)?;
        page.Initialize(None)?;
        page.WriteSource(&picture, std::ptr::null())?;
        page.Commit()?;
        encoder.Commit()?;
        Ok(Capture::Written)
    }
}
