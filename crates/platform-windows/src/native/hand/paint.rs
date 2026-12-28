//! A successful screen copy can still show nothing but the frame.
//! The probes run on a worker thread while WinUI and the compositor paint.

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
            if (0..3).any(|i| pair[i].abs_diff(pair[i + 4]) >= 32) {
                edges += 1;
                if edges == 24 {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::painted;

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
}
