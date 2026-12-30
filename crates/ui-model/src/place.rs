//! Where a window opens that belongs to the pointer, and which clicks were
//! not meant for it.

use std::time::{Duration, Instant};

/// A place or a size: to the right, and down.
pub type Point = (f64, f64);

/// The distance between the pointer and a window beside it.
const GAP: f64 = 12.0;
/// Half the smaller (vertical) margin of the Mac panel. At the rounded
/// corner this puts the pointer just inside the glass, clear of the buttons.
const CORNER_INSET: f64 = 6.0;
/// The pointer of a hand at rest moves this far.
const REST: f64 = 2.0;
/// Nobody answers a window sooner than this after it has come to the screen.
const UNSEEN: Duration = Duration::from_millis(150);

/// A part of a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub fn right(&self) -> f64 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }

    fn keep_top_center(&self, width: f64) -> Point {
        (self.left + (self.width - width) / 2.0, self.top)
    }

    /// The corner of a window of this size that is as near to the wanted one
    /// as the area allows. One that is larger begins at the corner of the
    /// area.
    fn inside(&self, (x, y): Point, (width, height): Point) -> Point {
        (
            x.min(self.right() - width).max(self.left),
            y.min(self.bottom() - height).max(self.top),
        )
    }
}

/// The pointer when a window opened there.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub pointer: Point,
    /// The part of the screen that windows may use.
    pub area: Area,
    /// The units of these numbers in one of the user interface.
    pub scale: f64,
    at: Instant,
    shown: Instant,
}

impl Opening {
    pub fn new(pointer: Point, area: Area, scale: f64) -> Opening {
        let at = Instant::now();
        Opening {
            pointer,
            area,
            scale,
            at,
            shown: at,
        }
    }

    /// The window has come to the screen, which can take a slow computer
    /// longer than a double click.
    pub fn show(&mut self, at: Instant) {
        self.shown = at;
    }

    /// The same for a window that has learned only later where the pointer
    /// was.
    pub fn since(mut self, at: Instant) -> Opening {
        (self.at, self.shown) = (at, at);
        self
    }

    /// The upper left corner of a window of this size.
    ///
    /// `under` is the point of the window that the pointer is on: the one that
    /// the user most likely clicks. Without one the window opens beside the
    /// pointer, for a user who has not asked for it and may be about to click
    /// something else.
    ///
    /// `old` is where the window is already. It then keeps its upper edge and
    /// its middle, so that nothing in it moves away from the pointer.
    pub fn corner(&self, size: Point, under: Option<Point>, old: Option<Area>) -> Point {
        let wanted = match (under, old) {
            (Some(_), Some(old)) => old.keep_top_center(size.0),
            (Some((x, y)), None) => (self.pointer.0 - x, self.pointer.1 - y),
            (None, old) => self.beside(size, old.map(|old| old.top)),
        };
        self.area.inside(wanted, size)
    }

    /// Put the pointer in the empty corner margin. Prefer right and down.
    /// If neither side fits on an axis, use the side with more room.
    /// An open window keeps its anchor.
    pub fn near_pointer(&self, size: Point, old: Option<Area>) -> Point {
        if let Some(old) = old {
            return self.area.inside(old.keep_top_center(size.0), size);
        }
        let inset = CORNER_INSET * self.scale;
        let start = |at: f64, length: f64, low: f64, high: f64| {
            let after = high - at;
            let before = at - low;
            if after >= length - inset || after >= before {
                at - inset
            } else {
                at + inset - length
            }
        };
        let left = start(self.pointer.0, size.0, self.area.left, self.area.right());
        let top = start(self.pointer.1, size.1, self.area.top, self.area.bottom());
        self.area.inside((left, top), size)
    }

    /// Below the pointer, above it where there is no room, or to the side of
    /// it when the window is too high for both.
    fn beside(&self, (width, height): Point, top: Option<f64>) -> Point {
        let gap = GAP * self.scale;
        let (x, y) = self.pointer;
        let (below, above) = (y + gap, y - gap - height);
        let (first, last) = (self.area.top, self.area.bottom() - height);
        let top = top.unwrap_or(if below <= last {
            below
        } else if above >= first {
            above
        } else {
            y - height / 2.0
        });
        let top = top.min(last).max(first);
        let is_clear = top >= below || top <= above;
        let sides = [x + gap, x - gap - width];
        let mut sides = sides
            .into_iter()
            .filter(|side| (self.area.left..=self.area.right() - width).contains(side));
        let side = if is_clear { None } else { sides.next() };
        (side.unwrap_or(x - width / 2.0), top)
    }

    /// Whether a click at this place is the second one of a double click on
    /// the link, which chooses nothing. `time` and `distance` are the ones of
    /// the system.
    pub fn is_second_click(&self, pointer: Point, time: Duration, distance: f64) -> bool {
        let is_soon = self.at.elapsed() < time || self.shown.elapsed() < UNSEEN;
        is_soon && self.is_near(pointer, distance)
    }

    /// Whether the user has not moved the pointer since then. A window that
    /// opens under a pointer hears of it too.
    pub fn is_at_rest(&self, pointer: Point) -> bool {
        self.is_near(pointer, REST * self.scale)
    }

    fn is_near(&self, (x, y): Point, distance: f64) -> bool {
        (x - self.pointer.0).abs() <= distance && (y - self.pointer.1).abs() <= distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        left: 1000.0,
        top: 30.0,
        width: 1920.0,
        height: 1050.0,
    };
    const SIZE: Point = (400.0, 200.0);

    fn at(x: f64, y: f64) -> Opening {
        Opening::new((x, y), AREA, 1.0)
    }

    #[test]
    fn the_window_opens_with_the_usual_choice_under_the_pointer() {
        let under = Some((60.0, 50.0));
        for (pointer, wanted) in [
            ((2000.0, 500.0), (1940.0, 450.0)),
            // It does not leave the screen.
            ((1010.0, 500.0), (1000.0, 450.0)),
            ((2910.0, 500.0), (2520.0, 450.0)),
            ((2000.0, 1070.0), (1940.0, 880.0)),
            ((2000.0, 5.0), (1940.0, 30.0)),
        ] {
            let corner = at(pointer.0, pointer.1).corner(SIZE, under, None);
            assert_eq!(corner, wanted, "{pointer:?}");
        }
    }

    #[test]
    fn the_pointer_lands_in_the_empty_corner_even_when_the_panel_flips() {
        for (x, y, wanted) in [
            (2000.0, 500.0, (1994.0, 494.0)),
            (2900.0, 100.0, (2506.0, 94.0)),
            (1020.0, 1050.0, (1014.0, 856.0)),
            (2900.0, 1050.0, (2506.0, 856.0)),
            (1000.0, 30.0, (1000.0, 30.0)),
            (2920.0, 1080.0, (2520.0, 880.0)),
        ] {
            assert_eq!(at(x, y).near_pointer(SIZE, None), wanted);
        }
        // A wide row stays below, a tall list stays to one side.
        assert_eq!(
            at(1700.0, 500.0).near_pointer((1540.0, 200.0), None),
            (1380.0, 494.0)
        );
        assert_eq!(
            at(2150.0, 500.0).near_pointer((400.0, 900.0), None),
            (2144.0, 180.0)
        );
        let display = Area {
            left: -1920.0,
            top: -1080.0,
            ..AREA
        };
        let opening = Opening::new((-56.0, -80.0), display, 2.0);
        assert_eq!(opening.near_pointer(SIZE, None), (-444.0, -268.0));
        let old = Area {
            left: -444.0,
            top: -268.0,
            width: 400.0,
            height: 200.0,
        };
        assert_eq!(
            opening.near_pointer((360.0, 220.0), Some(old)),
            (-424.0, -268.0)
        );
        // A taller update needs two more pixels above the lower edge.
        assert_eq!(
            opening.near_pointer((360.0, 240.0), Some(old)),
            (-424.0, -270.0)
        );
    }

    #[test]
    fn an_open_window_keeps_its_upper_edge_and_its_middle() {
        let old = Area {
            left: 1940.0,
            top: 450.0,
            width: 400.0,
            height: 200.0,
        };
        let corner = |size| at(2000.0, 500.0).corner(size, Some((60.0, 50.0)), Some(old));
        assert_eq!(corner((400.0, 300.0)), (1940.0, 450.0));
        assert_eq!(corner((500.0, 300.0)), (1890.0, 450.0));
        assert_eq!(corner((400.0, 800.0)), (1940.0, 280.0));
        assert_eq!(corner((3000.0, 2000.0)), (1000.0, 30.0));
    }

    #[test]
    fn a_window_that_nobody_asked_for_is_beside_the_pointer() {
        let corner = |x, y, size, top: Option<f64>| {
            let old = top.map(|top| Area { top, ..AREA });
            at(x, y).corner(size, None, old)
        };
        // Below, in the middle.
        assert_eq!(corner(2000.0, 500.0, SIZE, None), (1800.0, 512.0));
        assert_eq!(corner(1010.0, 500.0, SIZE, None), (1000.0, 512.0));
        // No room below.
        assert_eq!(corner(2000.0, 1000.0, SIZE, None), (1800.0, 788.0));
        // Too high for both: on the right, and on the left at the edge.
        let high = (400.0, 800.0);
        assert_eq!(corner(2000.0, 500.0, high, None), (2012.0, 100.0));
        assert_eq!(corner(2800.0, 700.0, high, None), (2388.0, 280.0));
        // One that has grown over the pointer goes beside it as well.
        assert_eq!(corner(2000.0, 500.0, high, Some(200.0)), (2012.0, 200.0));
        assert_eq!(corner(2000.0, 500.0, SIZE, Some(520.0)), (1800.0, 520.0));
    }

    #[test]
    fn a_double_click_is_over_when_the_time_is_or_the_pointer_has_moved() {
        let mut opening = at(2000.0, 500.0);
        let long = Duration::from_secs(3600);
        assert!(opening.is_second_click((2003.0, 497.0), long, 4.0));
        assert!(!opening.is_second_click((2005.0, 500.0), long, 4.0));
        std::thread::sleep(UNSEEN);
        let is_click = |opening: &Opening| {
            let short = Duration::from_millis(1);
            !opening.is_second_click((2000.0, 500.0), short, 4.0)
        };
        assert!(is_click(&opening));
        // The window has just come, and nobody can have seen it.
        opening.show(Instant::now());
        assert!(!is_click(&opening));
        let before = Instant::now().checked_sub(long);
        let late = before.map(|before| at(2000.0, 500.0).since(before));
        assert!(late.is_none_or(|late| is_click(&late)));
        assert!(opening.is_at_rest((2001.0, 500.0)));
        assert!(!opening.is_at_rest((2000.0, 503.0)));
    }
}
