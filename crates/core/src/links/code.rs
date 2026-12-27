//! A link as a QR code, for the camera of a phone.

use qrcodegen::{QrCode, QrCodeEcc};

use crate::link::Link;

/// The longest link with a code, in bytes. A longer one has more than 120
/// squares side by side, and a camera does not read them from a small picture.
const MOST: usize = 1200;

/// The squares of a code, without the white edge around them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Code {
    /// How many stand side by side.
    pub side: usize,
    /// Whether each one is black, row by row.
    pub dark: Vec<bool>,
}

/// Whether a link is short enough for a code.
pub fn fits(link: &Link) -> bool {
    link.url().as_str().len() <= MOST
}

/// The code for a link, in the form that has ASCII characters only: a phone
/// may read others in another encoding. `None` for a link that is too long.
/// This takes some milliseconds for a long one.
pub fn code(link: &Link) -> Option<Code> {
    if !fits(link) {
        return None;
    }
    let text = link.url().as_str();
    // A screen has no dirt or scratches, so the code can be coarse. The level
    // rises by itself where that costs no room.
    let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
    let side = code.size();
    let squares = (0..side).flat_map(|row| (0..side).map(move |column| (column, row)));
    Some(Code {
        side: usize::try_from(side).ok()?,
        dark: squares
            .map(|(column, row)| code.get_module(column, row))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(link: &str) -> Option<Code> {
        code(&Link::parse(link).unwrap())
    }

    #[test]
    fn a_code_has_the_three_marks_in_its_corners() {
        let code = of("https://links.example/page?id=1").unwrap();
        assert_eq!((code.side, code.dark.len()), (25, 25 * 25));
        let mark = "#######\
                    #.....#\
                    #.###.#\
                    #.###.#\
                    #.###.#\
                    #.....#\
                    #######";
        for (top, left) in [(0, 0), (0, 18), (18, 0)] {
            let at = |index: usize| (top + index / 7) * code.side + left + index % 7;
            let read = (0..49).map(|index| if code.dark[at(index)] { '#' } else { '.' });
            assert_eq!(read.collect::<String>(), mark, "{top} {left}");
        }
    }

    #[test]
    fn the_same_page_has_the_same_code_however_it_is_written() {
        let plain = of("https://xn--bcher-kva.example/stra%C3%9Fe");
        assert!(plain.is_some());
        assert_eq!(of("https://bücher.example/straße"), plain);
        assert_ne!(of("https://bücher.example/strasse"), plain);
    }

    #[test]
    fn a_link_that_no_camera_reads_has_no_code() {
        let link = |length: usize| format!("https://a.example/{}", "a".repeat(length - 18));
        assert!(of(&link(MOST)).unwrap().side <= 121);
        assert_eq!(of(&link(MOST + 1)), None);
    }
}
