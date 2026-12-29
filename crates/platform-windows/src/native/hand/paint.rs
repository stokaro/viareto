//! A successful screen copy can still show nothing but the frame.
//! The probes run on a worker thread while WinUI and the compositor paint.

fn contrasts(a: &[u8], b: &[u8]) -> bool {
    (0..3).any(|i| a[i].abs_diff(b[i]) >= 32)
}

fn edge(pair: &[u8]) -> bool {
    contrasts(pair, &pair[4..])
}

/// Test the inside of a BGRA image, away from the border and caption
/// buttons. Look for several edges, so a single stray pixel or a slight
/// change in the background tint does not count as a control.
pub fn painted(bytes: &[u8], stride: usize) -> bool {
    let height = bytes.len() / stride;
    let inset = stride / 4 / 10 * 4;
    let mut edges = 0;
    for row in bytes
        .chunks_exact(stride)
        .take(height - height / 10)
        .skip(height / 4)
    {
        let pixels = &row[inset..stride - inset];
        for pair in pixels.windows(8).step_by(4) {
            if edge(pair) {
                edges += 1;
                if edges == 24 {
                    return true;
                }
            }
        }
    }
    false
}

/// Automation already knows the title of a search result when the screen
/// can still show the short navigation labels underneath. Both sample titles
/// fill a line. Look for strokes across the width of each title's own box.
pub fn long_label(bytes: &[u8], stride: usize, bounds: [i32; 4]) -> bool {
    let Some([left, top, right, bottom]) = inside(bytes, stride, bounds) else {
        return false;
    };
    let third = (right - left) / 3;
    if third < 3 {
        return false;
    }
    for start in [left, left + third, right - third] {
        let mut rows = 0;
        for row in bytes[top * stride..bottom * stride].chunks_exact(stride) {
            let band = &row[start * 4..(start + third) * 4];
            // A vertical divider has only one edge. A stray pixel or a
            // horizontal rule cannot supply three rows of strokes.
            let mut edges = band.windows(8).step_by(4).filter(|pair| edge(pair));
            if edges.nth(1).is_some() {
                rows += 1;
                if rows == 3 {
                    break;
                }
            }
        }
        if rows < 3 {
            return false;
        }
    }
    true
}

/// The three checked browser switches have their thumb on the right and a
/// filled track on the left. Compare against the row just outside each
/// control, without assuming the user's accent color. A thin outline or a
/// thumb on its own does not fill a third of the width over several rows.
pub fn filled(bytes: &[u8], stride: usize, bounds: [i32; 4]) -> bool {
    let Some([left, top, right, bottom]) = inside(bytes, stride, bounds) else {
        return false;
    };
    let width = right - left;
    let margin = width / 8;
    if width < 12 || left < margin {
        return false;
    }
    let mut filled = 0;
    for row in bytes[top * stride..bottom * stride].chunks_exact(stride) {
        let (pixels, _) = row.as_chunks::<4>();
        let beside = &pixels[left - margin];
        let first = &pixels[left..left + width / 2];
        let ink = first
            .iter()
            .filter(|&pixel| contrasts(pixel, beside))
            .count();
        if ink > width / 3 {
            filled += 1;
        }
    }
    filled >= ((bottom - top) / 4).max(3)
}

fn inside(bytes: &[u8], stride: usize, bounds: [i32; 4]) -> Option<[usize; 4]> {
    let [Ok(left), Ok(top), Ok(right), Ok(bottom)] = bounds.map(usize::try_from) else {
        return None;
    };
    (left < right && top < bottom && right <= stride / 4 && bottom <= bytes.len() / stride)
        .then_some([left, top, right, bottom])
}

#[cfg(test)]
mod tests {
    use super::{filled, long_label, painted};

    #[test]
    fn a_checked_switch_needs_a_filled_track_in_the_picture() {
        let stride = 80 * 4;
        for (background, color) in [(0_u8, [16, 105, 78]), (255, [30, 30, 30])] {
            let mut image = vec![background; stride * 48];
            let bounds = [10, 8, 62, 40];
            let draw = |pixels: &mut [u8], from: usize, to: usize| {
                for row in pixels.chunks_exact_mut(stride).skip(15).take(18) {
                    let (pixels, _) = row.as_chunks_mut::<4>();
                    for pixel in &mut pixels[from..to] {
                        pixel[..3].copy_from_slice(&color);
                    }
                }
            };
            // The thumb has moved but the rest is just an outline.
            draw(&mut image, 10, 11);
            draw(&mut image, 49, 50);
            draw(&mut image, 34, 46);
            assert!(!filled(&image, stride, bounds));
            draw(&mut image, 11, 34);
            assert!(filled(&image, stride, bounds));
            assert!(!filled(&image, stride, [0, 0, 52, 32]));
            assert!(!filled(&image, stride, [10, 8, 62, 52]));
        }
    }

    #[test]
    fn a_caption_and_a_border_do_not_make_a_window_ready() {
        let stride = 986 * 4;
        for background in [0_u8, 255] {
            let ink = 255 - background;
            let mut image = vec![background; stride * 713];
            for (y, row) in image.chunks_exact_mut(stride).enumerate() {
                row[..4].fill(ink);
                row[stride - 4..].fill(ink);
                if y < 32 {
                    row[stride - 172..stride - 128].fill(ink);
                }
                // Alpha alone does not affect what the user sees.
                row[403] = ink;
            }
            image[stride * 200 + 400] = ink;
            assert!(!painted(&image, stride));
            for row in image.chunks_exact_mut(stride).skip(260).take(16) {
                row[400..464].fill(ink);
            }
            assert!(painted(&image, stride));
        }
    }

    #[test]
    fn both_suggestions_must_cover_the_navigation_behind_them() {
        let stride = 120 * 4;
        let first = [8, 24, 98, 36];
        let second = [8, 48, 98, 74];
        for background in [0_u8, 255] {
            let mut image = vec![background; stride * 96];
            let strokes = |image: &mut [u8], top: usize, xs: &[usize]| {
                for row in image.chunks_exact_mut(stride).skip(top).take(7) {
                    for &x in xs {
                        row[x * 4..(x + 2) * 4].fill(255 - background);
                    }
                }
            };
            for top in [26, 50] {
                strokes(&mut image, top, &[12, 17, 26, 31]);
            }
            assert!(painted(&image, stride));
            assert!(!long_label(&image, stride, first));
            strokes(&mut image, 26, &[47, 76]);
            assert!(long_label(&image, stride, first));
            assert!(!long_label(&image, stride, second));
            strokes(&mut image, 50, &[47, 76]);
            assert!(long_label(&image, stride, second));
            for invalid in [
                [0; 4],
                [-1, 24, 98, 36],
                [8, 24, 121, 36],
                [8, 48, 98, 97],
                [98, 24, 8, 36],
                [8, 36, 98, 24],
            ] {
                assert!(!long_label(&image, stride, invalid));
            }
        }
    }
}
