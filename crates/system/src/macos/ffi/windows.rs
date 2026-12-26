//! The processes that have a window. The system tells the owner, the place and
//! the size of each without a permission, and only the title needs one.
//! <https://developer.apple.com/documentation/coregraphics/cgwindowlistcopywindowinfo(_:_:)>

use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowBounds,
    kCGWindowIsOnscreen, kCGWindowLayer, kCGWindowOwnerPID,
};

/// What tells a window of the user from those that every app has for itself.
#[derive(Debug, PartialEq)]
pub struct Window {
    pub owner: i32,
    /// Zero for the windows of documents. Menus and panels are above.
    pub layer: i32,
    pub is_on_screen: bool,
    pub left: f64,
    pub width: f64,
    pub height: f64,
}

impl Window {
    /// A window that is minimized, hidden or in another space is off the
    /// screen, and so are some that no user has ever seen: a strip as high as
    /// the menu bar for each menu, points, and a square at the left edge.
    pub fn is_of_user(&self) -> bool {
        const STRIP: f64 = 60.0;
        const SQUARE: (f64, f64, f64) = (0.0, 500.0, 500.0);
        self.layer == 0
            && (self.is_on_screen
                || (self.width > STRIP
                    && self.height > STRIP
                    && (self.left, self.width, self.height) != SQUARE))
    }
}

/// All windows of this session. `None` for a process outside a window session,
/// such as one started over SSH.
pub fn all() -> Option<Vec<Window>> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, kCGNullWindowID)?;
    // SAFETY: every element is a dictionary with texts for its keys and
    // objects of Core Foundation for its values.
    let list =
        unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFType>>>(list) };
    Some(list.iter().filter_map(|window| read(&window)).collect())
}

fn read(window: &CFDictionary<CFString, CFType>) -> Option<Window> {
    // SAFETY: the system defines these texts for as long as the program runs.
    let (owner, layer, bounds, on_screen) = unsafe {
        (
            kCGWindowOwnerPID,
            kCGWindowLayer,
            kCGWindowBounds,
            kCGWindowIsOnscreen,
        )
    };
    let number = |key: &CFString| window.get(key)?.downcast::<CFNumber>().ok();
    let bounds = window.get(bounds)?.downcast::<CFDictionary>().ok()?;
    // SAFETY: as above, and `bounds` is one of its values.
    let bounds = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(bounds) };
    let length = |key: &'static str| {
        let value = bounds.get(&CFString::from_static_str(key))?;
        value.downcast::<CFNumber>().ok()?.as_f64()
    };
    let is_on_screen = window.get(on_screen);
    Some(Window {
        owner: number(owner)?.as_i32()?,
        layer: number(layer)?.as_i32()?,
        // It is missing while the window is off the screen.
        is_on_screen: is_on_screen.is_some_and(|value| {
            let value = value.downcast_ref::<CFBoolean>();
            value.is_some_and(CFBoolean::as_bool)
        }),
        left: length("X")?,
        width: length("Width")?,
        height: length("Height")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As macOS 15 and 26 told it about Safari, Chrome, Edge and Firefox.
    #[test]
    fn a_browser_without_a_window_has_only_windows_of_its_own() {
        let window = |is_on_screen, left, width, height| Window {
            owner: 1,
            layer: 0,
            is_on_screen,
            left,
            width,
            height,
        };
        for open in [
            window(true, 22.0, 980.0, 637.0),
            // Minimized, or hidden with the app.
            window(false, 22.0, 980.0, 637.0),
            window(false, 0.0, 1024.0, 686.0),
        ] {
            assert!(open.is_of_user(), "{open:?}");
        }
        for own in [
            window(false, 0.0, 1024.0, 24.0),
            window(false, 0.0, 1024.0, 30.0),
            window(false, 0.0, 1.0, 1.0),
            window(false, 0.0, 0.0, 0.0),
            window(false, 0.0, 576.0, 16.0),
            window(false, 0.0, 500.0, 500.0),
            Window {
                layer: 25,
                ..window(true, 0.0, 300.0, 300.0)
            },
        ] {
            assert!(!own.is_of_user(), "{own:?}");
        }
    }
}
