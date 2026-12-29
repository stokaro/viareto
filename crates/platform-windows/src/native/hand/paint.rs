//! A successful screen copy can still show nothing but the frame.
//! The probes run on a worker thread while WinUI and the compositor paint.

fn edge(pair: &[u8]) -> bool {
    (0..3).any(|i| pair[i].abs_diff(pair[i + 4]) >= 32)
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
    let [Ok(left), Ok(top), Ok(right), Ok(bottom)] = bounds.map(usize::try_from) else {
        return false;
    };
    if right > stride / 4 || bottom > bytes.len() / stride || bottom <= top {
        return false;
    }
    let third = right.saturating_sub(left) / 3;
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

#[cfg(test)]
mod tests {
    use super::{long_label, painted};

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
