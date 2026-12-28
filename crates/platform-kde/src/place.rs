//! Positions use one output in logical pixels. X11 gives its origin. A compositor
//! that keeps the pointer to itself still gets a usable, centered picker.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use viareto_ui_model::{Area, Opening, Point};

#[derive(Clone, Copy, Default)]
pub(crate) struct Place {
    opening: Option<Opening>,
    window: Option<Area>,
    shown: Option<Instant>,
    entered: Option<Opening>,
}

fn point(value: &Value) -> Option<Point> {
    Some((value["x"].as_f64()?, value["y"].as_f64()?))
}

impl Place {
    fn corner(&mut self, data: &Value) -> Option<Value> {
        let opening = self.opening?;
        let width = data["width"].as_f64()?;
        let height = data["height"].as_f64()?;
        let (x, y) = opening.corner((width, height), point(&data["under"]), self.window);
        let (left, top) = (x.round(), y.round());
        self.window = Some(Area {
            left,
            top,
            width,
            height,
        });
        Some(json!({"x":left, "y":top}))
    }

    fn on_screen(&self, (x, y): Point) -> Point {
        self.window.map_or((x, y), |a| (a.left + x, a.top + y))
    }

    /// Sway can give the first position well after a surface opens. Keep
    /// that local position for motion checks only. Moving the
    /// window at that point would put a different choice under the pointer.
    fn moved(&mut self, at: Point) -> bool {
        let at = self.on_screen(at);
        let Some(shown) = self.shown else {
            return false;
        };
        let opening = self.entered.get_or_insert_with(|| {
            self.opening
                .unwrap_or_else(|| Opening::new(at, Area::default(), 1.0).since(shown))
        });
        !opening.is_at_rest(at)
    }

    pub(crate) fn update(&mut self, input: &Value) -> Value {
        match input["op"].as_str().unwrap_or_default() {
            "begin" => {
                *self = Self::default();
                if let (Some(pointer), Some(size)) =
                    (point(&input["pointer"]), point(&input["size"]))
                {
                    let (left, top) = point(&input["origin"]).unwrap_or_default();
                    let screen = Area {
                        left,
                        top,
                        width: size.0,
                        height: size.1,
                    };
                    self.opening = Some(Opening::new(pointer, screen, 1.0));
                }
            }
            "corner" => return self.corner(input).unwrap_or_default(),
            "shown" if self.shown.is_none() => {
                let shown = Instant::now();
                self.shown = Some(shown);
                if let Some(opening) = &mut self.opening {
                    opening.show(shown);
                }
            }
            "motion" => return json!(point(input).is_some_and(|at| self.moved(at))),
            "press" => {
                let time = Duration::from_millis(input["interval"].as_u64().unwrap_or_default());
                let distance = input["distance"].as_f64().unwrap_or_default();
                // A motion synthesized by a press is not evidence that
                // the user clicked the original link at this position.
                let origin = self.opening;
                return json!(origin.zip(point(input)).is_some_and(|(opening, at)| {
                    opening.is_second_click(self.on_screen(at), time, distance)
                }));
            }
            _ => {}
        }
        Value::Null
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening() -> Place {
        let mut place = Place::default();
        place.update(&json!({"op":"begin", "pointer":{"x":600, "y":300},
            "size":{"x":1200,"y":700}}));
        place
    }

    #[test]
    fn the_work_area_can_be_left_of_the_primary_screen_and_below_a_panel() {
        let mut place = Place::default();
        place.update(&json!({"op":"begin", "pointer":{"x":-961,"y":38},
            "origin":{"x":-1000,"y":36}, "size":{"x":1000,"y":684}}));
        let answer = place.update(&json!({"op":"corner","under":{"x":70,"y":40},
            "width":420,"height":120}));
        assert_eq!(answer, json!({"x":-1000.0,"y":36.0}));
        assert_eq!(place.on_screen((39.0, 2.0)), (-961.0, 38.0));
    }

    #[test]
    fn only_a_second_click_at_the_link_is_ignored() {
        let mut place = opening();
        let data = json!({"op":"corner","under":{"x":70,"y":40},"width":420,"height":120});
        assert_eq!(place.update(&data), json!({"x":530.0,"y":260.0}));
        place.update(&json!({"op":"shown"}));
        let press = |x| json!({"op":"press","x":x,"y":40,"interval":500,"distance":5});
        assert_eq!(place.update(&press(71)), true);
        assert_eq!(place.update(&press(110)), false);
        assert_eq!(place.update(&json!({"op":"motion","x":71,"y":40})), false);
        assert_eq!(place.update(&json!({"op":"motion","x":150,"y":40})), true);
        let resize = json!({"op":"corner","under":{"x":100,"y":40},"width":460,"height":260});
        assert_eq!(place.update(&resize), json!({"x":510.0,"y":260.0}));
    }

    #[test]
    fn a_quiet_picker_avoids_the_link_and_a_new_output_forgets_it() {
        let mut place = opening();
        let corner = json!({"op":"corner","width":420,"height":120});
        let answer = place.update(&corner);
        assert!(answer["y"].as_f64().unwrap() > 300.0);
        place.update(&json!({"op":"begin"}));
        assert!(place.update(&corner).is_null());
        place.update(&json!({"op":"shown"}));
        let moved = |x| json!({"op":"motion","x":x,"y":33});
        assert_eq!(place.update(&moved(216)), false);
        assert_eq!(
            place.update(&json!({"op":"press","x":216,"y":33,"interval":500,"distance":5})),
            false
        );
        assert_eq!(place.update(&moved(220)), true);
        assert!(place.update(&corner).is_null());
    }
}
