//! What another app hands over for a service: the text that is selected
//! there, or a link.

use objc2::rc::Retained;
use objc2::{AnyThread as _, ClassType as _};
use objc2_app_kit::{
    NSAttributedStringAppKitDocumentFormats as _, NSLinkAttributeName, NSPasteboard,
    NSPasteboardTypeRTF, NSPasteboardTypeString,
};
use objc2_foundation::{NSArray, NSAttributedString, NSRange, NSString, NSURL};
use viareto_ui_model::Piece;

/// The parts of a selection. Text with a format has links behind its words,
/// and an app that hands over a link itself gives its address.
pub fn pieces(pasteboard: &NSPasteboard) -> Vec<Piece> {
    let mut pieces = urls(pasteboard);
    // SAFETY: the names are constants of the system.
    let (rtf, plain) = unsafe { (NSPasteboardTypeRTF, NSPasteboardTypeString) };
    let formatted = pasteboard.dataForType(rtf).and_then(|data| {
        // SAFETY: nobody asks for the attributes of the document.
        unsafe {
            NSAttributedString::initWithRTF_documentAttributes(
                NSAttributedString::alloc(),
                &data,
                None,
            )
        }
    });
    if let Some(text) = formatted.filter(|text| text.length() > 0) {
        pieces.extend(runs(&text));
    } else if let Some(text) = pasteboard.stringForType(plain) {
        pieces.push(Piece::Text(text.to_string()));
    }
    pieces
}

fn urls(pasteboard: &NSPasteboard) -> Vec<Piece> {
    let classes = NSArray::from_slice(&[NSURL::class()]);
    // SAFETY: NSURL can be read from a pasteboard, and there are no options.
    let found = unsafe { pasteboard.readObjectsForClasses_options(&classes, None) };
    found
        .iter()
        .flat_map(|found| found.iter())
        .filter_map(|url| url.downcast::<NSURL>().ok()?.absoluteString())
        .map(|url| Piece::Link(url.to_string()))
        .collect()
}

/// The text between the links, and the links.
fn runs(text: &NSAttributedString) -> Vec<Piece> {
    let whole = text.string();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut at = 0;
    while at < text.length() {
        let mut run = NSRange::new(at, 0);
        // SAFETY: the position is in the text, and the range is ours.
        let link =
            unsafe { text.attribute_atIndex_effectiveRange(NSLinkAttributeName, at, &raw mut run) };
        let end = run.end().max(at + 1);
        let piece = match link.and_then(address) {
            Some(link) => Piece::Link(link),
            None => {
                let words = whole.substringWithRange(NSRange::new(at, end - at));
                Piece::Text(words.to_string())
            }
        };
        // A link whose words have several formats is still one.
        if pieces.last() != Some(&piece) {
            pieces.push(piece);
        }
        at = end;
    }
    pieces
}

/// The link of an attribute, which is an address or a text.
fn address(link: Retained<objc2::runtime::AnyObject>) -> Option<String> {
    match link.downcast::<NSURL>() {
        Ok(url) => url.absoluteString().map(|url| url.to_string()),
        Err(link) => link.downcast::<NSString>().ok().map(|url| url.to_string()),
    }
}
